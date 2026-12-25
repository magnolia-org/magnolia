//! downloads from servers that could answer with anything.

use std::io::{self, Read};

pub const MEGABYTE: usize = 1024 * 1024;

pub fn is_web_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
}

/// a url without the parts that can hold a password or an api key, for logs and error messages.
pub fn without_secrets(url: &str) -> String {
    let Ok(mut url) = url::Url::parse(url) else { return "an invalid url".to_string() };
    url.set_query(None);
    url.set_fragment(None);
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.to_string()
}

/// downloads a file, giving up once it turns out larger than `limit` bytes.
pub(crate) async fn download(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    if !is_web_url(url) {
        return Err("only http and https links can be downloaded".to_string());
    }
    let response = reqwest::get(url).await.and_then(|r| r.error_for_status());
    read_body(response.map_err(describe)?, limit).await
}

pub(crate) async fn read_body(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(describe)? {
        if body.len() + chunk.len() > limit {
            return Err(too_large(limit));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// what went wrong, without the url it went wrong for.
pub(crate) fn describe(error: reqwest::Error) -> String {
    let error = error.without_url();
    match std::error::Error::source(&error) {
        Some(cause) => format!("{error}: {cause}"),
        None => error.to_string(),
    }
}

/// like `read_to_end`, but fails instead of filling the memory. archives can unpack to far more
/// than their own size.
pub(crate) fn read_limited(reader: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut content = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut content)?;
    if content.len() > limit {
        return Err(io::Error::other(too_large(limit)));
    }
    Ok(content)
}

fn too_large(limit: usize) -> String {
    format!("larger than the {} MB allowed", limit / MEGABYTE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_urls_pass() {
        assert!(is_web_url("https://example.com/a?b=c"));
        assert!(is_web_url("http://127.0.0.1:9117/"));
        for url in ["file:///etc/passwd", "--script=evil", "smb://host/share", "https://", "", "example.com"] {
            assert!(!is_web_url(url), "{url}");
        }
    }

    #[test]
    fn secrets_are_left_out() {
        let url = "https://user:pass@example.com/download?token=secret#part";
        assert_eq!(without_secrets(url), "https://example.com/download");
    }

    #[test]
    fn reading_stops_at_the_limit() {
        assert_eq!(read_limited(&b"abc"[..], 3).unwrap(), b"abc");
        assert!(read_limited(&b"abcd"[..], 3).is_err());
        assert!(read_limited(io::repeat(0), MEGABYTE).is_err());
    }
}
