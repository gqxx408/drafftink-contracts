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
    Whiteboard {
        doc_hash: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<String>,
        capability_jti: CapabilityJti,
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
