//! 稳定错误码。沿用项目验收规范 §5/§6：码稳定、消息只给人看、不含密钥。

use serde::{Deserialize, Serialize};

/// 跨产品稳定错误枚举。
///
/// ⚠️ 变体**只增不改**：删变体或改 `code()` 的字符串，等于让已发版的
/// Kotlin / ArkTS / Vue 侧 switch 落到 unknown 分支。新增语义请新增变体。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ContractError {
    #[error("E_CONTRACT_UNSUPPORTED_VERSION: 契约版本不受支持")]
    UnsupportedVersion,

    #[error("E_CONTRACT_INVALID: 契约字段无效")]
    Invalid,

    #[error("E_CONTRACT_SCOPE_DENIED: 数据域不匹配")]
    ScopeDenied,

    #[error("E_CONTRACT_CAPABILITY_EXPIRED: 能力卡券已过期或受众不匹配")]
    CapabilityExpired,

    #[error("E_CONTRACT_REDACTION_VIOLATION: 事件正文含禁止字段")]
    RedactionViolation,

    #[error("E_CONTRACT_EXPIRED: 令牌已过期")]
    Expired,

    #[error("E_CONTRACT_AUDIENCE_MISMATCH: 令牌受众不匹配")]
    AudienceMismatch,

    #[error("E_CONTRACT_ISSUER_MISMATCH: 令牌签发者不匹配")]
    IssuerMismatch,
}

impl ContractError {
    /// 稳定机器码，双端 switch 的唯一依据。
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedVersion => "E_CONTRACT_UNSUPPORTED_VERSION",
            Self::Invalid => "E_CONTRACT_INVALID",
            Self::ScopeDenied => "E_CONTRACT_SCOPE_DENIED",
            Self::CapabilityExpired => "E_CONTRACT_CAPABILITY_EXPIRED",
            Self::RedactionViolation => "E_CONTRACT_REDACTION_VIOLATION",
            Self::Expired => "E_CONTRACT_EXPIRED",
            Self::AudienceMismatch => "E_CONTRACT_AUDIENCE_MISMATCH",
            Self::IssuerMismatch => "E_CONTRACT_ISSUER_MISMATCH",
        }
    }

    /// 对外传输的错误载荷。消息里不含任何凭据或资源明文。
    pub fn payload(&self) -> ErrorPayload {
        ErrorPayload {
            code: self.code().to_owned(),
            message: self.to_string(),
        }
    }
}

/// 跨语言错误载荷（serde adjacent-tag 之外的显式结构，便于 FFI 映射）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

impl From<ContractError> for ErrorPayload {
    fn from(value: ContractError) -> Self {
        value.payload()
    }
}

pub type ContractResult<T> = Result<T, ContractError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_and_stable() {
        let all = [
            ContractError::UnsupportedVersion,
            ContractError::Invalid,
            ContractError::ScopeDenied,
            ContractError::CapabilityExpired,
            ContractError::RedactionViolation,
            ContractError::Expired,
            ContractError::AudienceMismatch,
            ContractError::IssuerMismatch,
        ];
        let mut codes: Vec<&str> = all.iter().map(|e| e.code()).collect();
        codes.sort_unstable();
        let n = codes.len();
        codes.dedup();
        assert_eq!(n, codes.len(), "错误码重复：{codes:?}");
        assert_eq!(ContractError::ScopeDenied.code(), "E_CONTRACT_SCOPE_DENIED");
    }

    #[test]
    fn payload_never_leaks_secret_words() {
        for err in [
            ContractError::Invalid,
            ContractError::CapabilityExpired,
            ContractError::ScopeDenied,
        ] {
            let payload = err.payload();
            let lower = payload.message.to_ascii_lowercase();
            assert!(!lower.contains("secret"));
            assert!(!lower.contains("password"));
            assert!(!lower.contains("token"));
        }
    }
}
