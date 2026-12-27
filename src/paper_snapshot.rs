//! 试卷快照：examgen → mistakes / homework 的离线分发契约。
//!
//! 老师从 examgen 导出一份**自包含**的试卷快照文件，经 IM 文件卡（msg\_type=8）
//! 或网盘分发，错题本导入后每题可溯源回 `paper_id + commit`。
//! 快照是**数据文件契约**，不走网络通道——错题本保持零联网红线。
//!
//! 溯源口径与 [`crate::assets::LinkCard::Paper`] 对齐：错题本不复制整份卷子，
//! 只在错题上记 `{paperId, commit, itemId}` 引用。

use serde::{Deserialize, Serialize};

use crate::error::{ContractError, ContractResult};

/// 快照格式当前版本。字段增删必须提升该值，读取方遇到高版本应明确报错。
pub const PAPER_SNAPSHOT_VERSION: u32 = 1;

/// 试卷快照文件：一份组卷结果在某 commit 上的完整可离线内容。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct PaperSnapshot {
    pub schema_version: u32,
    pub paper_id: String,
    /// Git 式 commit hash，快照内容的不可变锚点。
    pub commit: String,
    /// 短引用（doc\_hash 前缀），老师手抄/口述时用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub items: Vec<SnapshotItem>,
}

/// 快照中的单题：内容取自 examgen 已发布的 PaperRecord，字段为跨端安全子集。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct SnapshotItem {
    /// examgen 题目稳定 ID（stableId），跨 commit 不变。
    pub item_id: String,
    pub stem: String,
    /// 答案只随离线文件走；错题本红线是"OCR/导入永不猜测答案"，照搬即可。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(default)]
    pub options: Vec<SnapshotOption>,
    pub score: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<i32>,
    /// 难度/题型用字符串传输：契约 crate 不复制 examgen 私有枚举。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knowledge_path: Option<String>,
}

/// 选择题选项（examgen 的 `(id, text)` 元组线格式化为对象，便于各端映射）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct SnapshotOption {
    pub id: String,
    pub text: String,
}

/// 错题上的溯源引用：指向 examgen 试卷的某个 commit 的某道题。
///
/// 只存引用不存副本——快照更新（新 commit）后溯源仍指向导入那一刻的 commit。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct PaperSource {
    pub paper_id: String,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
}

impl PaperSnapshot {
    /// 结构性校验。语义校验（commit 是否真实存在）不属于契约 crate 职责。
    pub fn validate(&self) -> ContractResult<()> {
        if self.schema_version != PAPER_SNAPSHOT_VERSION {
            return Err(ContractError::UnsupportedVersion);
        }
        if self.paper_id.trim().is_empty() || self.commit.trim().is_empty() {
            return Err(ContractError::Invalid);
        }
        if self.items.is_empty() {
            return Err(ContractError::Invalid);
        }
        if let Some(h) = &self.doc_hash {
            if h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(ContractError::Invalid);
            }
        }
        if self.items.iter().any(|it| it.item_id.trim().is_empty()) {
            return Err(ContractError::Invalid);
        }
        Ok(())
    }

    /// 快照级溯源引用（不含具体题目）。
    pub fn source(&self) -> PaperSource {
        PaperSource {
            paper_id: self.paper_id.clone(),
            commit: self.commit.clone(),
            item_id: None,
        }
    }
}

impl PaperSource {
    /// 由快照 + 题内 ID 生成每题溯源。
    pub fn for_item(snapshot: &PaperSnapshot, item_id: &str) -> Self {
        Self {
            paper_id: snapshot.paper_id.clone(),
            commit: snapshot.commit.clone(),
            item_id: Some(item_id.to_owned()),
        }
    }

    pub fn is_well_formed(&self) -> bool {
        !self.paper_id.trim().is_empty() && !self.commit.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> PaperSnapshot {
        PaperSnapshot {
            schema_version: PAPER_SNAPSHOT_VERSION,
            paper_id: "paper-1".into(),
            commit: "c0ffee".into(),
            sid: Some("c0ffee1234567890".into()),
            doc_hash: Some("a".repeat(64)),
            title: Some("期中数学卷".into()),
            items: vec![SnapshotItem {
                item_id: "item-9".into(),
                stem: "$x^2$ 等于".into(),
                answer: Some("B".into()),
                options: vec![SnapshotOption {
                    id: "A".into(),
                    text: "1".into(),
                }],
                score: 3,
                minutes: Some(2),
                difficulty: Some("medium".into()),
                item_type: Some("choice".into()),
                knowledge_path: Some("代数/方程".into()),
            }],
        }
    }

    #[test]
    fn snapshot_roundtrip_uses_camel_case_wire() {
        let s = snapshot();
        assert_eq!(s.validate(), Ok(()));
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"schemaVersion\":1"));
        assert!(json.contains("\"paperId\":\"paper-1\""));
        assert!(json.contains("\"itemId\":\"item-9\""));
        let back: PaperSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn rejects_higher_version_and_empties() {
        let mut s = snapshot();
        s.schema_version = PAPER_SNAPSHOT_VERSION + 1;
        assert_eq!(s.validate(), Err(ContractError::UnsupportedVersion));

        let mut s = snapshot();
        s.items.clear();
        assert_eq!(s.validate(), Err(ContractError::Invalid));

        let mut s = snapshot();
        s.items[0].item_id = " ".into();
        assert_eq!(s.validate(), Err(ContractError::Invalid));
    }

    #[test]
    fn rejects_malformed_doc_hash() {
        let mut s = snapshot();
        s.doc_hash = Some("xyz".into());
        assert_eq!(s.validate(), Err(ContractError::Invalid));

        // doc_hash 缺省是合法的（快照先行、哈希后补的场景）。
        let mut s = snapshot();
        s.doc_hash = None;
        assert_eq!(s.validate(), Ok(()));
    }

    #[test]
    fn lenient_parsing_of_partial_items() {
        // 只给必填字段的 JSON 必须能解析（离线文件允许信息不全）。
        let json = r#"{"schemaVersion":1,"paperId":"p","commit":"c","items":[{"itemId":"i1","stem":"题干","score":5}]}"#;
        let s: PaperSnapshot = serde_json::from_str(json).unwrap();
        assert_eq!(s.validate(), Ok(()));
        assert!(s.items[0].answer.is_none());
        assert!(s.items[0].options.is_empty());
    }

    #[test]
    fn paper_source_derives_per_item() {
        let s = snapshot();
        let src = PaperSource::for_item(&s, "item-9");
        assert!(src.is_well_formed());
        assert_eq!(src.item_id.as_deref(), Some("item-9"));
        // 快照级 source 不带 item_id。
        assert_eq!(s.source().item_id, None);
    }
}
