//! 跨产品事件契约。
//!
//! 事件正文**只放 ID、哈希、版本号与时间**，不放成绩、评语、公式全文、
//! 学生姓名、文件路径或凭据。需要内容时由订阅方按 ID 调同步 API 拉取。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{ContractError, ContractResult};
use crate::identity::{Actor, ActorId, CapabilityJti, ClassId, SchoolId, SubjectId};

/// 事件信封版本。兼容变更不加版本；破坏性变更必须提升并保留旧版解析路径。
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub enum EventKind {
    PaperPublished,
    FormulaExported,
    GradeUpdated,
    /// 成绩经双人复核后正式发布。与 GradeUpdated（草稿录入）区分。
    GradePublished,
    AttendanceMarked,
    TimetableChanged,
    FileUploaded,
    FileShared,
    FileDeleted,
    FileVersionCreated,
}

impl EventKind {
    /// 事件总线 topic。租户隔离由 payload 的 `school_id` 与订阅方数据域共同保证。
    pub fn topic(&self) -> &'static str {
        match self {
            Self::PaperPublished => "paper.published",
            Self::FormulaExported => "formula.exported",
            Self::GradeUpdated => "grade.updated",
            Self::GradePublished => "grade.published",
            Self::AttendanceMarked => "attendance.marked",
            Self::TimetableChanged => "timetable.changed",
            Self::FileUploaded => "file.uploaded",
            Self::FileShared => "file.shared",
            Self::FileDeleted => "file.deleted",
            Self::FileVersionCreated => "file.version_created",
        }
    }
}

/// 事件正文。内部 tag 为 `kind`，与 `EventKind::topic()` 的语义一致。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub enum EventPayload {
    PaperPublished {
        school_id: SchoolId,
        paper_id: String,
        commit: String,
        /// ODF 快照哈希。可选字段，保证旧事件仍可反序列化（契约兼容变更）。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        doc_hash: Option<String>,
    },
    FormulaExported {
        school_id: SchoolId,
        asset_id: String,
        content_hash: String,
        reviewed_by: ActorId,
    },
    GradeUpdated {
        school_id: SchoolId,
        class_id: ClassId,
        subject_id: SubjectId,
        record_id: String,
    },
    /// 成绩发布：只带稳定引用与复核 ID，分数/评语由订阅方按 record_id 同步拉取。
    GradePublished {
        school_id: SchoolId,
        class_id: ClassId,
        subject_id: SubjectId,
        record_id: String,
        review_id: String,
    },
    AttendanceMarked {
        school_id: SchoolId,
        class_id: ClassId,
        day: String,
    },
    TimetableChanged {
        school_id: SchoolId,
        class_id: ClassId,
        version: u64,
    },
    FileUploaded {
        school_id: SchoolId,
        file_id: String,
        content_hash: String,
    },
    FileShared {
        school_id: SchoolId,
        file_id: String,
        capability_jti: CapabilityJti,
        expires_at: DateTime<Utc>,
    },
    FileDeleted {
        school_id: SchoolId,
        file_id: String,
    },
    FileVersionCreated {
        school_id: SchoolId,
        file_id: String,
        version_id: String,
    },
}

impl EventPayload {
    pub fn kind(&self) -> EventKind {
        match self {
            Self::PaperPublished { .. } => EventKind::PaperPublished,
            Self::FormulaExported { .. } => EventKind::FormulaExported,
            Self::GradeUpdated { .. } => EventKind::GradeUpdated,
            Self::GradePublished { .. } => EventKind::GradePublished,
            Self::AttendanceMarked { .. } => EventKind::AttendanceMarked,
            Self::TimetableChanged { .. } => EventKind::TimetableChanged,
            Self::FileUploaded { .. } => EventKind::FileUploaded,
            Self::FileShared { .. } => EventKind::FileShared,
            Self::FileDeleted { .. } => EventKind::FileDeleted,
            Self::FileVersionCreated { .. } => EventKind::FileVersionCreated,
        }
    }

    pub fn school_id(&self) -> &str {
        match self {
            Self::PaperPublished { school_id, .. }
            | Self::FormulaExported { school_id, .. }
            | Self::GradeUpdated { school_id, .. }
            | Self::GradePublished { school_id, .. }
            | Self::AttendanceMarked { school_id, .. }
            | Self::TimetableChanged { school_id, .. }
            | Self::FileUploaded { school_id, .. }
            | Self::FileShared { school_id, .. }
            | Self::FileDeleted { school_id, .. }
            | Self::FileVersionCreated { school_id, .. } => school_id,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct EventEnvelope {
    /// 幂等键：离线 outbox 重放时按此去重。
    pub event_id: String,
    pub schema_version: u32,
    pub occurred_at: DateTime<Utc>,
    pub actor: Actor,
    pub payload: EventPayload,
    /// 因果前置事件的 event_id（如「成绩发布」由「成绩录入」触发）。
    /// 消费方据此校验因果键完整性；空表示根事件。
    /// wire 兼容：`#[serde(default)]` 让旧 JSON 缺字段时可解析；
    /// `skip_serializing_if` 保证空值时黄金 V1 样本的字节完全不变。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<String>,
}

impl EventEnvelope {
    pub fn kind(&self) -> EventKind {
        self.payload.kind()
    }

    pub fn topic(&self) -> &'static str {
        self.kind().topic()
    }

    /// 校验信封版本、幂等键、主体与数据域一致性。
    pub fn validate(&self) -> ContractResult<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ContractError::UnsupportedVersion);
        }
        if self.event_id.is_empty() || !self.actor.is_well_formed() {
            return Err(ContractError::Invalid);
        }
        // 因果键完整性：不得自引用、不得空 id、不得重复。
        // 用 HashSet 去重，避免 O(n²) 且顺带抓住重复前置事件。
        if self
            .causes
            .iter()
            .any(|c| c.is_empty() || c == &self.event_id)
        {
            return Err(ContractError::Invalid);
        }
        if self
            .causes
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != self.causes.len()
        {
            return Err(ContractError::Invalid);
        }
        if !self.actor.scope.allows_school(self.payload.school_id()) {
            return Err(ContractError::ScopeDenied);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{ActorRole, Scope};
    use chrono::TimeZone;

    fn fixed_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 6, 0, 0, 0).unwrap()
    }

    fn envelope() -> EventEnvelope {
        EventEnvelope {
            event_id: "evt-1".into(),
            schema_version: SCHEMA_VERSION,
            occurred_at: fixed_now(),
            actor: Actor::new("teacher-1", ActorRole::Teacher, Scope::new("school-1")),
            payload: EventPayload::FileUploaded {
                school_id: "school-1".into(),
                file_id: "file-1".into(),
                content_hash: "a".repeat(64),
            },
            causes: vec![],
        }
    }

    #[test]
    fn topic_mapping_is_stable() {
        assert_eq!(EventKind::PaperPublished.topic(), "paper.published");
        assert_eq!(EventKind::FormulaExported.topic(), "formula.exported");
        assert_eq!(EventKind::GradeUpdated.topic(), "grade.updated");
        assert_eq!(EventKind::GradePublished.topic(), "grade.published");
        assert_eq!(EventKind::AttendanceMarked.topic(), "attendance.marked");
        assert_eq!(EventKind::TimetableChanged.topic(), "timetable.changed");
        assert_eq!(EventKind::FileUploaded.topic(), "file.uploaded");
        assert_eq!(EventKind::FileShared.topic(), "file.shared");
        assert_eq!(EventKind::FileDeleted.topic(), "file.deleted");
        assert_eq!(
            EventKind::FileVersionCreated.topic(),
            "file.version_created"
        );
    }

    #[test]
    fn grade_published_carries_references_only() {
        let payload = EventPayload::GradePublished {
            school_id: "school-1".into(),
            class_id: "class-1".into(),
            subject_id: "math".into(),
            record_id: "grade-1".into(),
            review_id: "review-1".into(),
        };
        assert_eq!(payload.kind(), EventKind::GradePublished);
        assert_eq!(payload.school_id(), "school-1");
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("grade-1"));
        assert!(!json.contains("score"));
        assert!(!json.contains("comment"));
        let parsed: EventPayload = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, payload);
    }

    #[test]
    fn envelope_round_trip_and_validation() {
        let e = envelope();
        assert!(e.validate().is_ok());
        let json = serde_json::to_string(&e).unwrap();
        let back: EventEnvelope = serde_json::from_str(&json).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn envelope_rejects_wrong_version_and_cross_tenant() {
        let mut e = envelope();
        e.schema_version = SCHEMA_VERSION + 1;
        assert_eq!(e.validate(), Err(ContractError::UnsupportedVersion));

        let mut e = envelope();
        e.payload = EventPayload::FileDeleted {
            school_id: "school-2".into(),
            file_id: "file-1".into(),
        };
        assert_eq!(e.validate(), Err(ContractError::ScopeDenied));
    }

    #[test]
    fn causes_defaults_empty_and_round_trips() {
        // 旧 JSON（无 causes 字段）必须能解析，且默认空。
        let old: EventEnvelope = serde_json::from_str(GOLDEN_V1_FILE_UPLOADED).unwrap();
        assert!(old.causes.is_empty());

        // 有因果键时正常往返。
        let mut e = envelope();
        e.causes = vec!["evt-root-1".into(), "evt-root-2".into()];
        assert!(e.validate().is_ok());
        let json = serde_json::to_string(&e).unwrap();
        assert!(json.contains("\"causes\":[\"evt-root-1\",\"evt-root-2\"]"));
        let back: EventEnvelope = serde_json::from_str(&json).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn causes_reject_self_reference_empty_and_duplicates() {
        let mut e = envelope();
        e.causes = vec!["evt-1".into()]; // 自引用
        assert_eq!(e.validate(), Err(ContractError::Invalid));

        let mut e = envelope();
        e.causes = vec![String::new()]; // 空 id
        assert_eq!(e.validate(), Err(ContractError::Invalid));

        let mut e = envelope();
        e.causes = vec!["evt-a".into(), "evt-a".into()]; // 重复
        assert_eq!(e.validate(), Err(ContractError::Invalid));
    }

    /// v1 wire 格式的黄金样本。字段改名、类型变更、tag 变化都会让本测试失败，
    /// 迫使作者显式评估是否提升 SCHEMA_VERSION 并保留旧版解析路径。
    /// 注意：外层 EventEnvelope 是 camelCase，而 EventPayload 内部字段是 snake_case
    /// （由 payload 上的 `#[serde(tag, rename_all = "snake_case")]` 决定）——这是历史 wire，勿"顺手统一"。
    const GOLDEN_V1_FILE_UPLOADED: &str = r#"{"eventId":"evt-golden-1","schemaVersion":1,"occurredAt":"2026-12-06T00:00:00Z","actor":{"id":"teacher-1","role":"teacher","scope":{"schoolId":"school-1"}},"payload":{"kind":"file_uploaded","school_id":"school-1","file_id":"file-1","content_hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}"#;

    #[test]
    fn golden_v1_envelope_reads_and_writes_identically() {
        let parsed: EventEnvelope = serde_json::from_str(GOLDEN_V1_FILE_UPLOADED).unwrap();
        assert!(parsed.validate().is_ok());
        assert_eq!(
            serde_json::to_string(&parsed).unwrap(),
            GOLDEN_V1_FILE_UPLOADED
        );
    }

    #[test]
    fn golden_v1_tolerates_new_optional_fields() {
        // 模拟兼容变更：payload 增加一个当前版本不知道的字段。
        // serde 默认忽略未知字段，旧消费者应能读新生产者发来的事件。
        let with_future_field = GOLDEN_V1_FILE_UPLOADED.replace(
            "\"content_hash\"",
            "\"future_field\":\"v2-value\",\"content_hash\"",
        );
        let parsed: EventEnvelope = serde_json::from_str(&with_future_field).unwrap();
        assert!(parsed.validate().is_ok());
        assert_eq!(parsed.kind(), EventKind::FileUploaded);
    }

    #[test]
    fn golden_v1_rejects_wire_shape_changes() {
        // 反证：改字段名或改 tag 会让解析失败——说明 golden 测试确实在守格式。
        let renamed = GOLDEN_V1_FILE_UPLOADED.replace("\"file_id\"", "\"fileId\"");
        assert!(serde_json::from_str::<EventEnvelope>(&renamed).is_err());
        let retagged = GOLDEN_V1_FILE_UPLOADED
            .replace("\"kind\":\"file_uploaded\"", "\"kind\":\"fileUploaded\"");
        assert!(serde_json::from_str::<EventEnvelope>(&retagged).is_err());
    }

    #[test]
    fn event_payload_never_contains_pii_keys() {
        let samples = [
            EventPayload::PaperPublished {
                school_id: "s".into(),
                paper_id: "p".into(),
                commit: "c".into(),
                doc_hash: Some("h".into()),
            },
            EventPayload::FormulaExported {
                school_id: "s".into(),
                asset_id: "a".into(),
                content_hash: "h".into(),
                reviewed_by: "t".into(),
            },
            EventPayload::GradeUpdated {
                school_id: "s".into(),
                class_id: "c".into(),
                subject_id: "sub".into(),
                record_id: "r".into(),
            },
            EventPayload::AttendanceMarked {
                school_id: "s".into(),
                class_id: "c".into(),
                day: "2026-12-06".into(),
            },
            EventPayload::TimetableChanged {
                school_id: "s".into(),
                class_id: "c".into(),
                version: 1,
            },
            EventPayload::FileShared {
                school_id: "s".into(),
                file_id: "f".into(),
                capability_jti: "j".into(),
                expires_at: fixed_now(),
            },
        ];
        for payload in samples {
            let json = serde_json::to_string(&payload)
                .unwrap()
                .to_ascii_lowercase();
            for banned in [
                "name",
                "score",
                "grade_value",
                "secret",
                "password",
                "token",
            ] {
                assert!(
                    !json.contains(banned),
                    "事件正文出现禁止字段 {banned}: {json}"
                );
            }
        }
    }
}
