//! 展台拍照跨产品交接契约。
//!
//! 本模块只定义 wire 格式与纯校验 helper，不做 I/O、不写文件、不拉起进程。
//! camera（GPL-3.0）与 drn（独立仓库）不直接链接本 crate（许可证边界），
//! 而是按这里的字段手写等价结构；本文件是两者的唯一口径真源。

use serde::{Deserialize, Serialize};

use crate::error::{ContractError, ContractResult};

/// 交接包当前版本。字段增删必须提升该值，读取方遇到高版本应明确报错。
pub const HANDOFF_VERSION: u32 = 1;

/// 支持的图片格式码，与 `.drn` v1 Image payload 的 `format` 字段一致。
pub const IMAGE_FORMAT_PNG: u8 = 0;
pub const IMAGE_FORMAT_JPEG: u8 = 1;
pub const IMAGE_FORMAT_WEBP: u8 = 2;

/// 单次拍照交接的限制：防止超大图片把 `.drn` 撑爆或拖垮 IPC。
pub const MAX_HANDOFF_BYTES: usize = 8 * 1024 * 1024;

/// 交接来源。未来可扩展 `ocr` / `scan`，读取方按未知来源明确报错。
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub enum CaptureSource {
    DocCamera,
}

/// 展台拍照交接引用。深链只传 ticket，本结构保存在 handoff 目录的 manifest 里。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "../../packages/drafftink-ui/src/types/"))]
pub struct CaptureRef {
    pub version: u32,
    pub handoff_id: String,
    pub source: CaptureSource,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub sha256_hex: String,
    /// 相对 handoff 目录的图片文件名，禁止绝对路径与 `..`。
    pub image_file: String,
    pub captured_at: String,
}

impl CaptureRef {
    pub fn validate(&self) -> ContractResult<()> {
        if self.version != HANDOFF_VERSION {
            return Err(ContractError::UnsupportedVersion);
        }
        if self.handoff_id.is_empty()
            || !safe_file_name(&self.image_file)
            || self.width == 0
            || self.height == 0
        {
            return Err(ContractError::Invalid);
        }
        if self.bytes == 0 || self.bytes > MAX_HANDOFF_BYTES {
            return Err(ContractError::Invalid);
        }
        if self.sha256_hex.len() != 64 || !self.sha256_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ContractError::Invalid);
        }
        if !matches!(
            self.mime.as_str(),
            "image/png" | "image/jpeg" | "image/webp"
        ) {
            return Err(ContractError::Invalid);
        }
        Ok(())
    }

    pub fn image_format(&self) -> ContractResult<u8> {
        match self.mime.as_str() {
            "image/png" => Ok(IMAGE_FORMAT_PNG),
            "image/jpeg" => Ok(IMAGE_FORMAT_JPEG),
            "image/webp" => Ok(IMAGE_FORMAT_WEBP),
            _ => Err(ContractError::Invalid),
        }
    }
}

/// 只接受简单文件名：不含路径分隔符、不含 `..`、非空。
pub fn safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name != "."
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CaptureRef {
        CaptureRef {
            version: HANDOFF_VERSION,
            handoff_id: "h-1".into(),
            source: CaptureSource::DocCamera,
            mime: "image/jpeg".into(),
            width: 1920,
            height: 1080,
            bytes: 1024,
            sha256_hex: "a".repeat(64),
            image_file: "h-1.jpg".into(),
            captured_at: "2026-12-06T20:00:00Z".into(),
        }
    }

    #[test]
    fn capture_ref_validates_and_maps_image_format() {
        let c = sample();
        assert!(c.validate().is_ok());
        assert_eq!(c.image_format().unwrap(), IMAGE_FORMAT_JPEG);
    }

    #[test]
    fn capture_ref_rejects_path_traversal_and_bad_version() {
        let mut c = sample();
        c.image_file = "../../etc/passwd".into();
        assert_eq!(c.validate(), Err(ContractError::Invalid));

        let mut c = sample();
        c.version = HANDOFF_VERSION + 1;
        assert_eq!(c.validate(), Err(ContractError::UnsupportedVersion));
    }

    #[test]
    fn capture_ref_rejects_oversize_and_unknown_mime() {
        let mut c = sample();
        c.bytes = MAX_HANDOFF_BYTES + 1;
        assert_eq!(c.validate(), Err(ContractError::Invalid));

        let mut c = sample();
        c.mime = "application/pdf".into();
        assert_eq!(c.validate(), Err(ContractError::Invalid));
    }

    #[test]
    fn safe_file_name_accepts_simple_names_only() {
        assert!(safe_file_name("snap-1.jpg"));
        assert!(!safe_file_name("../snap.jpg"));
        assert!(!safe_file_name("a\\b.jpg"));
        assert!(!safe_file_name(".."));
    }
}
