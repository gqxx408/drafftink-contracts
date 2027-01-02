//! 跨产品共享的资产引用 DTO。
//!
//! 所有产品只持有 **引用**，不复制字节：错题本原图、白板 `.drn` 快照、
//! 组卷导出的试卷、题库图片音频都通过 [`FileRef`] 指向校本网盘。

use serde::{Deserialize, Serialize};

use crate::identity::{ActorId, CapabilityJti};

/// 校本网盘文件引用。事件与消息卡片只传这个结构，不传文件内容。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct FileRef {
    pub file_id: String,
    /// Silo 对象 Key，由服务端生成，前端不自行拼路径。
    pub object_key: String,
    /// 客户端计算的 SHA-256，用于秒传与完整性校验。
    pub content_hash: String,
    pub size_bytes: u64,
    pub mime: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_jti: Option<CapabilityJti>,
}

impl FileRef {
    pub fn is_well_formed(&self) -> bool {
        !self.file_id.is_empty()
            && !self.object_key.is_empty()
            && self.content_hash.len() == 64
            && self.content_hash.bytes().all(|b| b.is_ascii_hexdigit())
            && !self.mime.is_empty()
    }
}

/// IM 消息中的结构化卡片。扩展 IM 已有的 `msg_type + payload`，不新增旁路通道。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub enum LinkCard {
    /// 白板快照：默认分享不可变 `.drn` 快照，而非实时协作会话。
    /// `file` 为网盘 `FileRef` 引用（P5），旧卡缺省时仍按 `doc_hash` 深链解析。
    Whiteboard {
        doc_hash: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<String>,
        capability_jti: CapabilityJti,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<FileRef>,
    },
    /// 试卷卡：按试卷 ID 与 commit 拉结构，错题本不复制整份卷子。
    Paper {
        paper_id: String,
        commit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        question_id: Option<String>,
    },
    /// 文件卡：网盘引用 + 能力卡券。
    File {
        file: FileRef,
        capability_jti: CapabilityJti,
    },
}

/// IM 白板快照卡载荷（`msg_type=9`）：默认分享不可变 `.drn` 快照。
///
/// 卡片只携带网盘 [`FileRef`] 与能力卡券 ID，不含文件字节；`doc_hash` 是 `.drn`
/// 快照字节的 SHA-256，供端侧校验内容未被替换。深链由 [`whiteboard_card_deep_link`] 生成。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct WhiteboardCardPayload {
    pub title: String,
    pub doc_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    pub file: FileRef,
    pub capability_jti: CapabilityJti,
}

impl WhiteboardCardPayload {
    pub fn is_well_formed(&self) -> bool {
        !self.title.trim().is_empty()
            && self.doc_hash.len() == 64
            && self.doc_hash.bytes().all(|b| b.is_ascii_hexdigit())
            && self.file.is_well_formed()
            && !self.capability_jti.is_empty()
    }
}

/// 白板快照卡深链：只传不透明引用（网盘 file_id、能力卡券 jti 与文档哈希），
/// 由 drn 经深链打开只读快照——延续“默认分享快照而非实时协作”的约束。
pub fn whiteboard_card_deep_link(file_id: &str, capability_jti: &str, doc_hash: &str) -> String {
    format!(
        "drafftink://notes/open?file={}&cap={}&hash={}",
        urlencode(file_id),
        urlencode(capability_jti),
        urlencode(doc_hash)
    )
}

fn urlencode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// IM 试卷卡载荷（`msg_type=10`）：分享 examgen 试卷的不可变引用（paper_id + commit）。
///
/// 卡片不携带试卷内容——收卡端凭能力卡券按引用拉取（`GET /api/papers/by-ref`），
/// 错题本收卷时同样只落 `{paperId, commit, itemId}` 溯源，不复制整份卷子。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct PaperCardPayload {
    pub title: String,
    pub paper_id: String,
    pub commit: String,
    pub capability_jti: CapabilityJti,
}

impl PaperCardPayload {
    pub fn is_well_formed(&self) -> bool {
        !self.title.trim().is_empty()
            && !self.paper_id.trim().is_empty()
            && !self.commit.trim().is_empty()
            && !self.capability_jti.is_empty()
    }
}

/// 试卷卡深链：只传不透明引用（试卷 ID、commit、能力卡券 jti），
/// 由 examgen 经深链打开只读试卷预览。
pub fn paper_card_deep_link(paper_id: &str, commit: &str, capability_jti: &str) -> String {
    format!(
        "drafftink://examgen/open?paper={}&commit={}&cap={}",
        urlencode(paper_id),
        urlencode(commit),
        urlencode(capability_jti)
    )
}

/// 错题本 OCR 公式资产。只有人工校对确认后的资产才能进入组卷。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
// ts-rs 只在测试编译期启用：生产构建仍保持契约 crate 零额外依赖。
// `cargo test --release` 会把 TS 声明写到 packages/drafftink-ui/src/types/。
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct FormulaAsset {
    pub asset_id: String,
    pub latex: String,
    pub svg: String,
    pub source_mistake_id: String,
    pub reviewed_by: ActorId,
    pub content_hash: String,
}

impl FormulaAsset {
    /// 未校对的资产不应生成：`reviewed_by` 为空即视为未校对。
    pub fn is_reviewed(&self) -> bool {
        !self.reviewed_by.is_empty() && !self.latex.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_ref() -> FileRef {
        FileRef {
            file_id: "file-1".into(),
            object_key: "d/school-1/ab/cd/abcdef".into(),
            content_hash: "a".repeat(64),
            size_bytes: 1024,
            mime: "application/pdf".into(),
            version_id: None,
            capability_jti: None,
        }
    }

    #[test]
    fn file_ref_rejects_non_sha256_hash() {
        let mut f = file_ref();
        assert!(f.is_well_formed());
        f.content_hash = "xyz".into();
        assert!(!f.is_well_formed());
    }

    #[test]
    fn link_card_wire_tag_is_stable() {
        let card = LinkCard::Paper {
            paper_id: "paper-1".into(),
            commit: "c1".into(),
            question_id: None,
        };
        let json = serde_json::to_string(&card).unwrap();
        assert!(json.contains("\"type\":\"paper\""));
        let back: LinkCard = serde_json::from_str(&json).unwrap();
        assert_eq!(back, card);
    }

    #[test]
    fn whiteboard_card_payload_round_trip_and_validation() {
        let card = WhiteboardCardPayload {
            title: "一次函数板书".into(),
            doc_hash: "c".repeat(64),
            node_id: Some("node-1".into()),
            file: file_ref(),
            capability_jti: "jti-1".into(),
        };
        assert!(card.is_well_formed());
        let json = serde_json::to_string(&card).unwrap();
        assert!(json.contains("\"docHash\""));
        assert!(json.contains("\"capabilityJti\""));
        let back: WhiteboardCardPayload = serde_json::from_str(&json).unwrap();
        assert_eq!(back, card);

        let mut bad = card.clone();
        bad.doc_hash = "not-a-sha256".into();
        assert!(!bad.is_well_formed());
        bad = card.clone();
        bad.title = "  ".into();
        assert!(!bad.is_well_formed());
        bad = card.clone();
        bad.capability_jti = String::new();
        assert!(!bad.is_well_formed());
        bad = card;
        bad.file.content_hash = "xyz".into();
        assert!(!bad.is_well_formed());
    }

    #[test]
    fn paper_card_payload_round_trip_and_validation() {
        let card = PaperCardPayload {
            title: "期中数学卷".into(),
            paper_id: "paper-1".into(),
            commit: "abc123".into(),
            capability_jti: "jti-1".into(),
        };
        assert!(card.is_well_formed());
        let json = serde_json::to_string(&card).unwrap();
        assert!(json.contains("\"paperId\""));
        assert!(json.contains("\"capabilityJti\""));
        let back: PaperCardPayload = serde_json::from_str(&json).unwrap();
        assert_eq!(back, card);

        let mut bad = card.clone();
        bad.title = "  ".into();
        assert!(!bad.is_well_formed());
        bad = card.clone();
        bad.paper_id = String::new();
        assert!(!bad.is_well_formed());
        bad = card.clone();
        bad.commit = " ".into();
        assert!(!bad.is_well_formed());
        bad = card.clone();
        bad.capability_jti = String::new();
        assert!(!bad.is_well_formed());

        let link = paper_card_deep_link("paper 1", "c/1", "jti/1");
        assert!(
            link.starts_with("drafftink://examgen/open?paper=paper%201&commit=c%2F1&cap=jti%2F1")
        );
        assert!(!link.contains(' '));
    }

    #[test]
    fn whiteboard_deep_link_encodes_references_only() {
        let link = whiteboard_card_deep_link("file 1", "jti/1", &"d".repeat(64));
        assert!(link.starts_with("drafftink://notes/open?file=file%201&cap=jti%2F1&hash="));
        assert!(!link.contains(' '));
        // 旧白板卡（无 file 字段）仍可反序列化：兼容性保护。
        let legacy = r#"{"type":"whiteboard","doc_hash":"h","capability_jti":"j"}"#;
        let card: LinkCard = serde_json::from_str(legacy).unwrap();
        assert!(matches!(card, LinkCard::Whiteboard { file: None, .. }));
    }

    #[test]
    fn formula_asset_requires_human_review() {
        let mut f = FormulaAsset {
            asset_id: "asset-1".into(),
            latex: "\\frac{1}{2}".into(),
            svg: "<svg/>".into(),
            source_mistake_id: "mistake-1".into(),
            reviewed_by: String::new(),
            content_hash: "b".repeat(64),
        };
        assert!(!f.is_reviewed());
        f.reviewed_by = "teacher-1".into();
        assert!(f.is_reviewed());
    }
}
