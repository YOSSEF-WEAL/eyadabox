use super::super::Result;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
pub const MAX_BYTES: u64 = 10_000_000;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Jpeg,
    Png,
    Webp,
    Pdf,
}
impl Kind {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Pdf => "application/pdf",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Pdf => "pdf",
        }
    }
    pub fn from_mime(mime: &str) -> Result<Self> {
        match mime {
            "image/jpeg" => Ok(Self::Jpeg),
            "image/png" => Ok(Self::Png),
            "image/webp" => Ok(Self::Webp),
            "application/pdf" => Ok(Self::Pdf),
            _ => Err("ATTACHMENT_TYPE".into()),
        }
    }
    pub fn matches(self, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        ext == self.extension() || (self == Self::Jpeg && ext == "jpeg")
    }
}
// Bounded structural signatures, not a full image/PDF decoder. HTML/SVG/executables are never accepted.
// Phones append metadata after the picture data, so an image end marker is looked for in the whole
// file (`complete`) instead of being required as its last bytes.
fn detect(head: &[u8], tail: &[u8], size: u64) -> Result<Kind> {
    if head.starts_with(&[255, 216, 255]) && size >= 5 {
        return Ok(Kind::Jpeg);
    }
    if head.len() >= 33
        && head.starts_with(b"\x89PNG\r\n\x1a\n")
        && head[8..16] == *b"\0\0\0\rIHDR"
        && head[16..20] != [0; 4]
        && head[20..24] != [0; 4]
    {
        return Ok(Kind::Png);
    }
    if head.len() >= 20
        && &head[..4] == b"RIFF"
        && &head[8..12] == b"WEBP"
        && matches!(&head[12..16], b"VP8 " | b"VP8L" | b"VP8X")
        && u32::from_le_bytes(head[4..8].try_into().unwrap()) as u64 + 8 <= size
    {
        return Ok(Kind::Webp);
    }
    if head.len() >= 8
        && head.starts_with(b"%PDF-")
        && matches!(head[5], b'1' | b'2')
        && head[6] == b'.'
        && head[7].is_ascii_digit()
        && contains(tail, b"%%EOF")
    {
        return Ok(Kind::Pdf);
    }
    Err("ATTACHMENT_TYPE".into())
}
fn contains(bytes: &[u8], marker: &[u8]) -> bool {
    bytes.windows(marker.len()).any(|part| part == marker)
}
fn complete(kind: Kind, bytes: &[u8]) -> bool {
    match kind {
        Kind::Jpeg => contains(&bytes[3..], &[255, 217]),
        Kind::Png => contains(bytes, b"\0\0\0\0IEND\xaeB`\x82"),
        Kind::Webp | Kind::Pdf => true,
    }
}
pub struct Loaded {
    pub kind: Kind,
    pub bytes: Vec<u8>,
}
// Metadata and at most 64+1024 bytes are read before type/extension checks; oversized files never
// allocate a file-sized buffer. A second bounded read/recheck handles a changing selected file.
pub fn read(path: &Path) -> Result<Loaded> {
    let mut file = File::open(path).map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let meta = file.metadata().map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let size = meta.len();
    if !meta.is_file() || size == 0 {
        return Err("ATTACHMENT_EMPTY".into());
    }
    if size > MAX_BYTES {
        return Err("ATTACHMENT_TOO_LARGE".into());
    }
    let mut head = vec![0; size.min(64) as usize];
    file.read_exact(&mut head)
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let tail_len = size.min(1024);
    file.seek(SeekFrom::End(-(tail_len as i64)))
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let mut tail = vec![0; tail_len as usize];
    file.read_exact(&mut tail)
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let kind = detect(&head, &tail, size)?;
    if !kind.matches(path) {
        return Err("ATTACHMENT_EXTENSION".into());
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let mut bytes = Vec::with_capacity(size as usize);
    file.by_ref()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("ATTACHMENT_TOO_LARGE".into());
    }
    if file
        .metadata()
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?
        .modified()
        .ok()
        != meta.modified().ok()
    {
        return Err("ATTACHMENT_FILE_CHANGED".into());
    }
    if bytes.len() as u64 != size
        || file
            .metadata()
            .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?
            .len()
            != size
        || detect(
            &bytes[..bytes.len().min(64)],
            &bytes[bytes.len().saturating_sub(1024)..],
            size,
        )? != kind
    {
        return Err("ATTACHMENT_FILE_CHANGED".into());
    }
    if !complete(kind, &bytes) {
        return Err("ATTACHMENT_TYPE".into());
    }
    Ok(Loaded { kind, bytes })
}
pub fn data_url(kind: Kind, bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(32 + bytes.len().div_ceil(3) * 4);
    output.push_str("data:");
    output.push_str(kind.mime());
    output.push_str(";base64,");
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as usize;
        let b = *chunk.get(1).unwrap_or(&0) as usize;
        let c = *chunk.get(2).unwrap_or(&0) as usize;
        output.push(ALPHABET[a >> 2] as char);
        output.push(ALPHABET[((a & 3) << 4) | (b >> 4)] as char);
        output.push(if chunk.len() > 1 {
            ALPHABET[((b & 15) << 2) | (c >> 6)] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[c & 63] as char
        } else {
            '='
        });
    }
    output
}
