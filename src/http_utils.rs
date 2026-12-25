//! Cross-cutting HTTP helpers shared by the Jira and Confluence API layers.

use anyhow::{Context, Result};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;

/// Complement of RFC 3986 `pchar` (`unreserved / pct-encoded / sub-delims /
/// ":" / "@"`) — every byte we must percent-encode when interpolating user
/// input into a URL path segment.
///
/// All `gen-delims` (`:`, `/`, `?`, `#`, `[`, `]`, `@`) other than `:` and
/// `@` are encoded; `:` and `@` are technically legal inside a path segment
/// but we still encode them defensively because Atlassian path segments
/// never contain them in practice and tolerating them invites injection
/// surprises. Sub-delims (`!$&'()*+,;=`) are pass-through because clap
/// accepts them only in benign forms.
pub(crate) const PATH_SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'/')
    .add(b':')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// Percent-encode a single URL path segment.
///
/// Use at every site that interpolates **user input** into a URL path.
/// Query parameters go through reqwest's `.query()` builder, which handles
/// its own encoding — do not chain this helper for query values.
///
/// A server-returned identifier that reaches a path segment goes through here
/// too — a Confluence comment or property id arrives in a response and then
/// chooses the next request's path, which is exactly the position this guards.
/// The cloud ID is the one exception, and only because
/// `config::validate_cloud_id` has already narrowed it to `[A-Za-z0-9-]`.
pub(crate) fn encode_path_segment(segment: &str) -> String {
    utf8_percent_encode(segment, PATH_SEGMENT).to_string()
}

/// Write a response's body to `file`, replacing what is there, and report the
/// path and the size. The file appears whole or not at all, so a transfer that
/// breaks off leaves nothing that reads as the attachment.
pub(crate) async fn save_body(mut response: reqwest::Response, file: &Path) -> Result<Value> {
    let directory = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let failed = || format!("Failed to write '{}'", file.display());
    let mut partial = tempfile::NamedTempFile::new_in(directory).with_context(failed)?;
    let mut size = 0;
    // Without the address: one a download was redirected to is signed.
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        partial.write_all(&chunk).with_context(failed)?;
        size += chunk.len();
    }
    partial.persist(file).with_context(failed)?;
    Ok(json!({ "path": file.display().to_string(), "size": size }))
}

/// Map a filename extension to a Content-Type for multipart uploads.
///
/// Without an explicit type Confluence stores attachments as
/// `application/octet-stream`, which suppresses inline image/PDF previews. This
/// is a deterministic extension→type lookup (a fixed, conventional table — the
/// same mapping every browser and web server uses), **not** content sniffing:
/// it never inspects the bytes. Unknown extensions fall back to
/// `application/octet-stream`, and callers can override the result explicitly.
pub(crate) fn content_type_for_filename(filename: &str) -> &'static str {
    let ext = std::path::Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "tif" | "tiff" => "image/tiff",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "xml" => "application/xml",
        "yaml" | "yml" => "application/yaml",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "md" => "text/markdown",
        "txt" | "log" => "text/plain",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_through_safe_chars() {
        assert_eq!(encode_path_segment("MDW-207"), "MDW-207");
        assert_eq!(encode_path_segment("abc_123.def~ghi"), "abc_123.def~ghi");
    }

    #[test]
    fn encodes_space() {
        assert_eq!(encode_path_segment("MDW 207"), "MDW%20207");
    }

    #[test]
    fn encodes_slash() {
        assert_eq!(encode_path_segment("a/b"), "a%2Fb");
    }

    #[test]
    fn encodes_brackets() {
        // RFC 3986 gen-delims — must be encoded inside path segments to avoid
        // ambiguity with IPv6 host syntax in other URL components.
        assert_eq!(encode_path_segment("a[1]"), "a%5B1%5D");
    }

    #[test]
    fn encodes_at_and_colon() {
        assert_eq!(encode_path_segment("u@h"), "u%40h");
        assert_eq!(encode_path_segment("a:b"), "a%3Ab");
    }

    #[test]
    fn encodes_query_delimiters() {
        assert_eq!(encode_path_segment("a?b"), "a%3Fb");
        assert_eq!(encode_path_segment("a#b"), "a%23b");
    }

    #[test]
    fn double_encodes_already_encoded_input() {
        // Defense in depth: we never trust callers to pre-encode. Passing an
        // already-encoded segment intentionally double-encodes so the raw
        // bytes round-trip unchanged on the server side.
        assert_eq!(encode_path_segment("MDW%20207"), "MDW%2520207");
    }

    #[test]
    fn encodes_unicode_bytes() {
        // utf8 multi-byte sequences are percent-encoded byte by byte.
        let encoded = encode_path_segment("café");
        assert_eq!(encoded, "caf%C3%A9");
    }

    #[test]
    fn empty_string() {
        assert_eq!(encode_path_segment(""), "");
    }

    #[test]
    fn content_type_maps_common_extensions_case_insensitively() {
        assert_eq!(content_type_for_filename("diagram.png"), "image/png");
        assert_eq!(content_type_for_filename("PHOTO.JPG"), "image/jpeg");
        assert_eq!(content_type_for_filename("logo.svg"), "image/svg+xml");
        assert_eq!(content_type_for_filename("report.pdf"), "application/pdf");
        assert_eq!(content_type_for_filename("data.tar.gz"), "application/gzip");
    }

    #[test]
    fn content_type_falls_back_to_octet_stream() {
        assert_eq!(
            content_type_for_filename("archive.unknown"),
            "application/octet-stream"
        );
        assert_eq!(
            content_type_for_filename("Makefile"),
            "application/octet-stream"
        );
        assert_eq!(content_type_for_filename(""), "application/octet-stream");
    }
}
