//! 统一身份相关契约：主体、数据域与能力卡券声明。
//!
//! 本模块只描述 `drafftink-id` 签发的内容，不实现 JWT 签发/验签，也不取系统时间；
//! 所有时间检查都传入 `now`，便于跨端用同一假时钟做测试。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{ContractError, ContractResult};

/// 不透明主体 ID，由 `drafftink-id` 签发，禁止直接使用学号/工号。
pub type ActorId = String;
pub type SchoolId = String;
pub type ClassId = String;
pub type SubjectId = String;
pub type CapabilityJti = String;

/// ABAC 数据域。空集合表示**不具备**该类数据域，而不是「全部」。
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct Scope {
    pub school_id: SchoolId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_ids: Vec<ClassId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subject_ids: Vec<SubjectId>,
    /// 家长端绑定关系：仅能访问自己孩子的数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub student_id: Option<ActorId>,
}

impl Scope {
    pub fn new(school_id: impl Into<SchoolId>) -> Self {
        Self {
            school_id: school_id.into(),
            ..Self::default()
        }
    }

    pub fn allows_school(&self, school_id: &str) -> bool {
        !self.school_id.is_empty() && self.school_id == school_id
    }

    pub fn allows_class(&self, class_id: &str) -> bool {
        self.class_ids.iter().any(|c| c == class_id)
    }

    pub fn allows_subject(&self, subject_id: &str) -> bool {
        self.subject_ids.iter().any(|s| s == subject_id)
    }

    /// 家长只能访问自己孩子；非家长角色不因 `student_id` 获得额外权限。
    pub fn allows_student(&self, student_id: &str) -> bool {
        self.student_id.as_deref() == Some(student_id)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub enum ActorRole {
    #[default]
    Student,
    Teacher,
    ClassTeacher,
    Parent,
    Dean,
    SchoolAdmin,
    AssetAdmin,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct Actor {
    pub id: ActorId,
    pub role: ActorRole,
    pub scope: Scope,
}

impl Actor {
    pub fn new(id: impl Into<ActorId>, role: ActorRole, scope: Scope) -> Self {
        Self {
            id: id.into(),
            role,
            scope,
        }
    }

    pub fn is_well_formed(&self) -> bool {
        !self.id.is_empty() && !self.scope.school_id.is_empty()
    }
}

/// Access token 的跨产品 DTO。JWT 的注册声明保持小写，业务字段沿用 camelCase。
///
/// 本 crate 不负责密码学验签；产品侧用同一结构解码后调用 [`Self::validate_at`]
/// 做纯口径校验，确保五个产品对 exp / aud / iss / scope 的判断完全一致。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct AccessClaims {
    pub sub: ActorId,
    pub aud: String,
    pub iss: String,
    pub exp: i64,
    pub iat: i64,
    pub role: ActorRole,
    pub scope: Scope,
}

/// 签发时间的合理性窗口。契约不取墙上时钟，只描述口径；调用方用 `now` 注入当前时间。
///
/// - `max_clock_skew`：允许 token 的 `iat` 略微领先于 `now`，容忍跨机时钟偏差；
/// - `max_age`：拒绝签发过久的 token，即使其 `exp` 尚未到达（压缩截获重放窗口）。
///
/// access token 的 TTL 是 900 秒，24 小时的 `max_age` 对正常签发留足余量。
pub const DEFAULT_MAX_CLOCK_SKEW_SECS: i64 = 60;
pub const DEFAULT_MAX_AGE_SECS: i64 = 24 * 60 * 60;

impl AccessClaims {
    pub fn actor(&self) -> Actor {
        Actor {
            id: self.sub.clone(),
            role: self.role,
            scope: self.scope.clone(),
        }
    }

    /// 纯校验：时间由调用方注入；不取系统时钟、不做密码学验签。
    /// `expected_aud`/`expected_iss` 为 None 时只校验结构与有效期。
    ///
    /// 使用默认签发时间窗口（见 `DEFAULT_MAX_CLOCK_SKEW_SECS` / `DEFAULT_MAX_AGE_SECS`）。
    pub fn validate_at(
        &self,
        now: DateTime<Utc>,
        expected_aud: Option<&str>,
        expected_iss: Option<&str>,
    ) -> ContractResult<Actor> {
        self.validate_at_with_policy(
            now,
            expected_aud,
            expected_iss,
            DEFAULT_MAX_CLOCK_SKEW_SECS,
            DEFAULT_MAX_AGE_SECS,
        )
    }

    /// 可自定义签发时间窗口的校验；产品若需要更严格（或更宽松）的重放窗口用此方法。
    /// 校验顺序固定：结构 → aud/iss → iat 合理性 → exp 有效期 → scope 自洽。
    pub fn validate_at_with_policy(
        &self,
        now: DateTime<Utc>,
        expected_aud: Option<&str>,
        expected_iss: Option<&str>,
        max_clock_skew_secs: i64,
        max_age_secs: i64,
    ) -> ContractResult<Actor> {
        if self.sub.is_empty() || self.aud.is_empty() || self.iss.is_empty() {
            return Err(ContractError::Invalid);
        }
        if let Some(expected) = expected_aud {
            if self.aud != expected {
                return Err(ContractError::AudienceMismatch);
            }
        }
        if let Some(expected) = expected_iss {
            if self.iss != expected {
                return Err(ContractError::IssuerMismatch);
            }
        }
        let iat = DateTime::from_timestamp(self.iat, 0).ok_or(ContractError::Invalid)?;
        if iat > now + chrono::Duration::seconds(max_clock_skew_secs) {
            return Err(ContractError::Invalid);
        }
        if now > iat + chrono::Duration::seconds(max_age_secs) {
            return Err(ContractError::Invalid);
        }
        let exp = DateTime::from_timestamp(self.exp, 0).ok_or(ContractError::Invalid)?;
        if exp <= now {
            return Err(ContractError::Expired);
        }
        let actor = self.actor();
        if !actor.is_well_formed() {
            return Err(ContractError::Invalid);
        }
        Ok(actor)
    }
}

/// 能力卡券权限级别。默认拒绝：未显式声明的能力不得推断为可写。
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub enum Capability {
    #[default]
    Viewer,
    Commenter,
    Editor,
}

/// 能力卡券声明。_IM 深链与网盘分享共用同一结构_，由各产品自行验签。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct CapabilityClaims {
    /// 目标产品，如 `drive` / `whiteboard` / `im`。
    pub aud: String,
    pub sub: ActorId,
    pub jti: CapabilityJti,
    pub exp: DateTime<Utc>,
    pub scope: Scope,
    pub permission: Capability,
    /// 绑定的资源 ID；None 表示不绑定具体资源。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
}

impl CapabilityClaims {
    /// 在给定时刻校验受众、主体、唯一 ID、过期时间与资源绑定。
    /// 不取系统时间；`now` 必须由调用方注入。
    pub fn validate_at(
        &self,
        now: DateTime<Utc>,
        expected_aud: &str,
        expected_resource: Option<&str>,
    ) -> ContractResult<()> {
        if self.aud.is_empty() || self.sub.is_empty() || self.jti.is_empty() {
            return Err(ContractError::Invalid);
        }
        if self.aud != expected_aud {
            return Err(ContractError::AudienceMismatch);
        }
        if self.exp <= now {
            return Err(ContractError::CapabilityExpired);
        }
        if let Some(resource) = expected_resource {
            if self.resource.as_deref() != Some(resource) {
                return Err(ContractError::ScopeDenied);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn fixed_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 6, 0, 0, 0).unwrap()
    }

    #[test]
    fn scope_default_is_deny() {
        let scope = Scope::new("school-1");
        assert!(scope.allows_school("school-1"));
        assert!(!scope.allows_school("school-2"));
        assert!(!scope.allows_class("class-1"));
        assert!(!scope.allows_subject("math"));
        assert!(!scope.allows_student("stu-1"));
    }

    #[test]
    fn capability_validation_is_injected_time_and_audience_bound() {
        let claims = CapabilityClaims {
            aud: "drive".into(),
            sub: "teacher-1".into(),
            jti: "jti-1".into(),
            exp: fixed_now() + chrono::Duration::minutes(10),
            scope: Scope::new("school-1"),
            permission: Capability::Viewer,
            resource: Some("file-1".into()),
        };
        assert!(claims
            .validate_at(fixed_now(), "drive", Some("file-1"))
            .is_ok());
        assert_eq!(
            claims.validate_at(fixed_now(), "im", Some("file-1")),
            Err(ContractError::AudienceMismatch)
        );
        assert_eq!(
            claims.validate_at(fixed_now(), "drive", Some("file-2")),
            Err(ContractError::ScopeDenied)
        );
        assert_eq!(
            claims.validate_at(
                fixed_now() + chrono::Duration::minutes(11),
                "drive",
                Some("file-1")
            ),
            Err(ContractError::CapabilityExpired)
        );
    }

    #[test]
    fn access_claims_validation_is_shared_dto_helpers() {
        let now = fixed_now();
        let claims = AccessClaims {
            sub: "teacher-1".into(),
            aud: "drive".into(),
            iss: "drafftink-id".into(),
            exp: (now + chrono::Duration::minutes(10)).timestamp(),
            iat: now.timestamp(),
            role: ActorRole::Teacher,
            scope: Scope::new("school-1"),
        };
        let actor = claims
            .validate_at(now, Some("drive"), Some("drafftink-id"))
            .unwrap();
        assert_eq!(actor.id, "teacher-1");
        assert_eq!(actor.role, ActorRole::Teacher);
        assert_eq!(
            claims.validate_at(now, Some("im"), Some("drafftink-id")),
            Err(ContractError::AudienceMismatch)
        );
        assert_eq!(
            claims.validate_at(now, Some("drive"), Some("other-idp")),
            Err(ContractError::IssuerMismatch)
        );
        assert_eq!(
            claims.validate_at(now + chrono::Duration::minutes(11), Some("drive"), None),
            Err(ContractError::Expired)
        );
    }

    #[test]
    fn access_claims_rejects_future_and_stale_iat() {
        let now = fixed_now();
        let claims = AccessClaims {
            sub: "teacher-1".into(),
            aud: "drive".into(),
            iss: "drafftink-id".into(),
            exp: (now + chrono::Duration::minutes(10)).timestamp(),
            iat: now.timestamp(),
            role: ActorRole::Teacher,
            scope: Scope::new("school-1"),
        };
        // 签发时间领先当前时间超过 skew：拒绝（伪造或时钟异常）。
        assert_eq!(
            claims.validate_at(now - chrono::Duration::seconds(61), None, None),
            Err(ContractError::Invalid)
        );
        // 容忍范围内的时钟偏差：放行。
        assert!(claims
            .validate_at(now - chrono::Duration::seconds(30), None, None)
            .is_ok());
        // 签发过久：拒绝，即使 exp 未到（压缩重放窗口）。
        let stale = AccessClaims {
            exp: (now + chrono::Duration::minutes(10)).timestamp(),
            iat: (now - chrono::Duration::hours(25)).timestamp(),
            ..claims.clone()
        };
        assert_eq!(
            stale.validate_at(now, None, None),
            Err(ContractError::Invalid)
        );
        // 自定义宽松策略可放行同一个 token。
        assert!(stale
            .validate_at_with_policy(now, None, None, 60, 48 * 60 * 60)
            .is_ok());
    }
}
