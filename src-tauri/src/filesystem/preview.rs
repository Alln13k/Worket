//! Lightweight previews: text/code (truncated), images (data URL), else binary info.

use std::fs;
use std::io::Read;
use std::path::Path;

use base64::Engine;
use serde::Serialize;

use super::paths::resolve_in_root;
use crate::error::{AppError, AppResult};

pub const MAX_TEXT_BYTES: usize = 512 * 1024;
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Preview {
    Text {
        content: String,
        language: String,
        truncated: bool,
    },
    Image {
        #[serde(rename = "dataUrl")]
        data_url: String,
    },
    Binary {
        size: u64,
    },
}

fn image_mime(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        _ => return None,
    })
}

pub fn language_for(ext: &str) -> &'static str {
    match ext {
        "rs" => "rust",
        "ts" | "tsx" | "mts" | "cts" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "py" => "python",
        "md" | "markdown" | "mdx" => "markdown",
        "json" | "jsonc" => "json",
        "toml" => "toml",
        "yml" | "yaml" => "yaml",
        "html" | "htm" => "html",
        "css" | "scss" | "sass" | "less" => "css",
        "c" | "h" => "c",
        "cpp" | "hpp" | "cc" | "cxx" => "cpp",
        "cs" => "csharp",
        "java" | "kt" | "kts" => "java",
        "go" => "go",
        "rb" => "ruby",
        "php" => "php",
        "sh" | "bash" | "zsh" => "shell",
        "ps1" | "psm1" => "powershell",
        "bat" | "cmd" => "batch",
        "sql" => "sql",
        "xml" | "csproj" | "svg" => "xml",
        "swift" => "swift",
        "lua" => "lua",
        "dart" => "dart",
        "vue" | "svelte" => "html",
        _ => "text",
    }
}

pub fn preview(root: &Path, rel: &str) -> AppResult<Preview> {
    let p = resolve_in_root(root, rel)?;
    if !p.is_file() {
        return Err(AppError::NotFound("Fichier".into()));
    }
    let size = fs::metadata(&p)?.len();
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if let Some(mime) = image_mime(&ext) {
        if size <= MAX_IMAGE_BYTES {
            let bytes = fs::read(&p)?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
            return Ok(Preview::Image {
                data_url: format!("data:{mime};base64,{b64}"),
            });
        }
        return Ok(Preview::Binary { size });
    }
    let mut buf = Vec::with_capacity(size.min(MAX_TEXT_BYTES as u64) as usize);
    fs::File::open(&p)?
        .take(MAX_TEXT_BYTES as u64)
        .read_to_end(&mut buf)?;
    if buf.iter().take(8192).any(|b| *b == 0) {
        return Ok(Preview::Binary { size });
    }
    let truncated = size as usize > MAX_TEXT_BYTES;
    let content = match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => {
            // A cut in the middle of a multi-byte char is fine; real invalid UTF-8 is binary.
            let valid = e.utf8_error().valid_up_to();
            if truncated && valid + 4 >= e.as_bytes().len() {
                String::from_utf8_lossy(&e.as_bytes()[..valid]).into_owned()
            } else {
                return Ok(Preview::Binary { size });
            }
        }
    };
    Ok(Preview::Text {
        content,
        language: language_for(&ext).to_string(),
        truncated,
    })
}
