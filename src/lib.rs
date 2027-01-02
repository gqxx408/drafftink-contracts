//! # drafftink-contracts
//!
//! drafftink 产品线五个产品（作业、IM、错题本、白板、题库组卷）与校本网盘之间的
//! **跨产品契约**：稳定 DTO、事件信封、能力卡券声明与错误码。
//!
//! ## 分层红线
//!
//! - 本 crate **只定义数据契约**，不做 I/O：不连数据库、不读文件、不发网络请求、不取墙上时钟；
//! - **不签名、不验签、不加密**，只描述 token 声明与事件的结构，签发与校验由各产品实现；
//! - **不依赖** tokio / tauri / uniffi / axum / rusqlite / sqlx，任何端都能引用；
//! - 事件正文只放 ID 与哈希，**不放**成绩、公式全文、学生姓名、文件路径或凭据。
//!
//! ## Wire 约定
//!
//! 结构体字段统一 `camelCase`（与 IM 消息 payload、Tauri command 参数一致），
//! 枚举值统一 `snake_case`，事件 topic 使用 `domain.action` 形式（如 `paper.published`）。
//! 错误码是稳定机器码（如 `E_CONTRACT_SCOPE_DENIED`），调用方按 `code` 分支，
//! **不得**解析自然语言消息。
//!
//! ## 版本策略
//!
//! [`events::SCHEMA_VERSION`] 是事件信封版本。新增可选字段属于兼容变更；
//! 删除字段、改字段类型、改枚举 tag 属于破坏性变更，必须提升该常量并保留旧版解析路径。

pub mod answer_judge;
pub mod assets;
pub mod audit;
pub mod capture;
pub mod error;
pub mod events;
pub mod exchange;
pub mod identity;
pub mod latex_norm;
pub mod paper_snapshot;

pub use answer_judge::{infer_answer_kind, judge_answer, AnswerKind, AnswerVerdict, GradeSource};
pub use assets::{
    paper_card_deep_link, whiteboard_card_deep_link, FileRef, FormulaAsset, LinkCard,
    PaperCardPayload, WhiteboardCardPayload,
};
pub use audit::{audit_action, AuditEvent, AUDIT_SCHEMA_VERSION, RESULT_DENIED, RESULT_OK};
pub use capture::{
    safe_file_name, CaptureRef, CaptureSource, HANDOFF_VERSION, IMAGE_FORMAT_JPEG,
    IMAGE_FORMAT_PNG, IMAGE_FORMAT_WEBP, MAX_HANDOFF_BYTES,
};
pub use error::{ContractError, ContractResult, ErrorPayload};
pub use events::{EventEnvelope, EventKind, EventPayload, SCHEMA_VERSION};
pub use exchange::{
    compute_question_stats, ExchangeAnswer, ExchangePaperRef, ExchangeQuestion,
    ExchangeQuestionKind, ExchangeResponse, ExchangeResultPackage, ExchangeStudent,
    HomeworkPackage, ItemScore, QuestionStat, StudentResult,
};
pub use identity::{
    AccessClaims, Actor, ActorId, ActorRole, Capability, CapabilityClaims, CapabilityJti, ClassId,
    SchoolId, Scope, SubjectId,
};
pub use latex_norm::{norm_latex, strip_outer_braces};
pub use paper_snapshot::{
    PaperSnapshot, PaperSource, SnapshotItem, SnapshotOption, PAPER_SNAPSHOT_VERSION,
};
