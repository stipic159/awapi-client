use bytes::Bytes;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
    Audio,
    Document,
    Sticker,
    Ptv,
    Gif,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaMeta {
    pub kind: MediaKind,
    pub mimetype: String,
    pub filename: Option<String>,
    pub size: u64,
    pub caption: Option<String>,
    pub is_voice_note: bool,
    pub media_handle: String,
}

#[derive(Debug, Clone)]
pub struct DownloadedMedia {
    pub bytes: Bytes,
    pub mimetype: String,
    pub s3_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum MediaUpload {
    Bytes {
        data: Bytes,
        filename: String,
        mimetype: String,
    },
    Base64 {
        data: String,
        filename: Option<String>,
        mimetype: Option<String>,
    },
    Url {
        url: String,
        filename: Option<String>,
    },
}
