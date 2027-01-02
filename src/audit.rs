//! 全局敏感操作审计契约。
//!
//! 校园场景里「谁在什么时间看了哪个班的学情、导出了谁的错题本」属于灰色地带，
//! 因此所有涉及学生数据的读/导出都要留下**统一形状**的只追加记录：
//! 操作者、动作、对象、时间、结果、可选明细。
//!
//! 本 crate 只定义数据契约，不碰数据库、时钟与网络；落库与只追加保证由
//! `drafftink-id`（全局汇总）与各数据主权服务（本地留痕）实现。

use chrono::DateTime;
use serde::{Deserialize, Serialize};

/// 审计契约版本（字段名/语义发生破坏性变更时递增）。
pub const AUDIT_SCHEMA_VERSION: u32 = 1;

/// 稳定动作名（点分 `domain.action`，便于按类筛选与告警）。
pub mod audit_action {
    /// 身份登录（成功/失败）。
    pub const LOGIN: &str = "login";
    /// 能力卡券签发。
    pub const CAPABILITY_ISSUE: &str = "capability.issue";
    /// 能力卡券撤销。
    pub const CAPABILITY_REVOKE: &str = "capability.revoke";
    /// 查看班级学情（成绩单快照、热力图、预警汇总、订正汇总等）。
    pub const ANALYTICS_VIEW_CLASS: &str = "analytics.view_class";
    /// 查看单个学生学情/掌握度。
    pub const ANALYTICS_VIEW_STUDENT: &str = "analytics.view_student";
    /// 导出错题本（JSON/CSV/备份包；对象为账号与学期或具体学生）。
    pub const MISTAKES_EXPORT: &str = "mistakes.export";
    /// 角色时间窗/学期边界变更。
    pub const ROLE_ASSIGNMENT_CHANGE: &str = "role.assignment_change";
}

pub const RESULT_OK: &str = "ok";
pub const RESULT_DENIED: &str = "denied";

const MAX_ACTOR_LEN: usize = 128;
const MAX_ACTION_LEN: usize = 128;
const MAX_TARGET_LEN: usize = 256;
const MAX_DETAIL_LEN: usize = 1024;

/// 一条只追加审计记录。字段全部为可序列化字符串，便于跨服务转发与入库。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    /// 操作者主体 ID（不写用户名/口令/令牌明文）。
    pub actor: String,
    /// 稳定动作名，见 [`audit_action`]。
    pub action: String,
    /// 动作对象，如 `class:12` / `student:34` / `account:{id}/term:{id}`。
    pub target: String,
    /// RFC3339 时间戳，由记录方取墙上时钟。
    pub occurred_at: String,
    /// `ok` 或 `denied`。
    #[serde(default = "default_result")]
    pub result: String,
    /// 必要上下文（如 `read_only=expired_semester`），不得放敏感明文或凭据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

fn default_result() -> String {
    RESULT_OK.to_string()
}

impl AuditEvent {
    /// 校验字段非空、长度有界、时间可解析、结果取值合法。
    ///
    /// 审计表只追加不可改，因此**写入前**必须做严格校验，避免脏数据永久留痕。
    pub fn is_well_formed(&self) -> bool {
        !self.actor.is_empty()
            && self.actor.len() <= MAX_ACTOR_LEN
            && !self.action.is_empty()
            && self.action.len() <= MAX_ACTION_LEN
            && !self.target.is_empty()
            && self.target.len() <= MAX_TARGET_LEN
            && DateTime::parse_from_rfc3339(&self.occurred_at).is_ok()
            && (self.result == RESULT_OK || self.result == RESULT_DENIED)
            && self
                .detail
                .as_ref()
                .is_none_or(|d| d.len() <= MAX_DETAIL_LEN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AuditEvent {
        AuditEvent {
            actor: "teacher-1".into(),
            action: audit_action::ANALYTICS_VIEW_CLASS.into(),
            target: "class:12".into(),
            occurred_at: "2026-09-01T08:30:00Z".into(),
            result: RESULT_OK.into(),
            detail: Some("semester=2026-2027-1".into()),
        }
    }

    #[test]
    fn audit_event_round_trip() {
        let e = sample();
        assert!(e.is_well_formed());
        let json = serde_json::to_string(&e).unwrap();
        assert!(json.contains("\"occurredAt\""));
        let back: AuditEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(e, back);
    }

    #[test]
    fn audit_event_rejects_dirty_fields() {
        let mut e = sample();
        e.actor.clear();
        assert!(!e.is_well_formed());

        let mut e = sample();
        e.occurred_at = "not-a-timestamp".into();
        assert!(!e.is_well_formed());

        let mut e = sample();
        e.result = "maybe".into();
        assert!(!e.is_well_formed());

        let mut e = sample();
        e.detail = Some("x".repeat(MAX_DETAIL_LEN + 1));
        assert!(!e.is_well_formed());
    }
}
