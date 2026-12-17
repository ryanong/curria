//! M3U playlist text: reading its entries and appending one while keeping
//! every existing line exactly as it was.

use anyhow::{Result, bail};

/// A playlist file's text, decoded.
pub struct M3u {
    text: String,
}

impl M3u {
    /// Decode a playlist file. `.m3u8` must be UTF-8; plain `.m3u` falls back
    /// to Latin-1, the encoding most tools wrote it in.
    pub fn decode(bytes: Vec<u8>, utf8_only: bool) -> Result<Self> {
        match String::from_utf8(bytes) {
            Ok(text) => Ok(Self {
                text: strip_bom(text),
            }),
            Err(_) if utf8_only => bail!("not valid UTF-8"),
            Err(error) => Ok(Self {
                text: error.into_bytes().iter().map(|&b| b as char).collect(),
            }),
        }
    }

    /// An empty extended playlist.
    pub fn new_extended() -> Self {
        Self {
            text: "#EXTM3U\n".to_string(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Track entries in order: every non-blank line that is not a directive
    /// or comment.
    pub fn entries(&self) -> Vec<&str> {
        self.text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect()
    }

    /// Whether the playlist is extended (`#EXTM3U`), so entries carry
    /// `#EXTINF` lines.
    pub fn is_extended(&self) -> bool {
        self.text.trim_start().starts_with("#EXTM3U")
    }

    /// Whether any existing entry is an absolute path, so a new entry should
    /// be written the same way.
    pub fn uses_absolute_entries(&self) -> bool {
        self.entries()
            .iter()
            .any(|entry| entry.starts_with('/') || entry.starts_with("file:"))
    }

    /// Append one entry (and its `#EXTINF` line when the playlist is
    /// extended), in the file's own line ending.
    pub fn append(&mut self, entry: &str, info: Option<&str>) {
        let newline = if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push_str(newline);
        }
        if let (true, Some(info)) = (self.is_extended(), info) {
            self.text.push_str(&format!("#EXTINF:{info}{newline}"));
        }
        self.text.push_str(entry);
        self.text.push_str(newline);
    }
}

/// An entry as a filesystem path: `file://` URIs are percent-decoded.
pub fn entry_path(entry: &str) -> String {
    match entry.strip_prefix("file://") {
        Some(uri_path) => percent_decode(uri_path.strip_prefix("localhost").unwrap_or(uri_path)),
        None => entry.to_string(),
    }
}

fn strip_bom(text: String) -> String {
    text.strip_prefix('\u{feff}')
        .map(str::to_string)
        .unwrap_or(text)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                i += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}
