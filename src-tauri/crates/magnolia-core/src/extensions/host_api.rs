//! the functions scripts can call. this is all they can reach: no files and no other programs.

use regex::Regex;
use reqwest::Method;
use rhai::{Array, Dynamic, Engine, Map as RhaiMap};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use super::http;
use crate::dates::parse_date;
use crate::search::ranking::parse_size;
use crate::search::{magnet, parse_release};

pub(super) type ScriptResult<T> = Result<T, Box<rhai::EvalAltResult>>;

/// public trackers added to magnets built from a bare info hash
const DEFAULT_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://tracker.dler.org:6969/announce",
];

pub(super) fn register(engine: &mut Engine) {
    engine.register_fn("http_get", |url: &str| http::request(Method::GET, url, None, None));
    engine.register_fn("http_get", |url: &str, headers: RhaiMap| {
        http::request(Method::GET, url, None, Some(&headers))
    });
    engine.register_fn("http_get_all", |urls: Array| http::get_all(urls, None));
    engine.register_fn("http_get_all", |urls: Array, headers: RhaiMap| {
        http::get_all(urls, Some(&headers))
    });
    engine.register_fn("http_post", |url: &str, body: &str| {
        http::request(Method::POST, url, Some(body), None)
    });
    engine.register_fn("http_post", |url: &str, body: &str, headers: RhaiMap| {
        http::request(Method::POST, url, Some(body), Some(&headers))
    });

    // json
    engine.register_fn("json_parse", |s: &str| -> ScriptResult<Dynamic> {
        let value: serde_json::Value =
            serde_json::from_str(s).map_err(|e| format!("json_parse: {}", e))?;
        rhai::serde::to_dynamic(value).map_err(|e| format!("json_parse: {}", e).into())
    });
    engine.register_fn("json_stringify", |d: Dynamic| -> ScriptResult<String> {
        let value: serde_json::Value =
            rhai::serde::from_dynamic(&d).map_err(|e| format!("json_stringify: {}", e))?;
        serde_json::to_string(&value).map_err(|e| format!("json_stringify: {}", e).into())
    });

    // regex
    engine.register_fn("regex_matches", |pattern: &str, text: &str| -> ScriptResult<bool> {
        Ok(cached_regex(pattern)?.is_match(text))
    });
    // the first match as [whole, group1, group2, ...], empty when there is none
    engine.register_fn("regex_capture", |pattern: &str, text: &str| -> ScriptResult<Array> {
        let re = cached_regex(pattern)?;
        let mut out = Array::new();
        if let Some(caps) = re.captures(text) {
            for i in 0..caps.len() {
                out.push(caps.get(i).map(|m| m.as_str()).unwrap_or("").into());
            }
        }
        Ok(out)
    });
    // every match, each as an array like regex_capture gives
    engine.register_fn(
        "regex_capture_all",
        |pattern: &str, text: &str| -> ScriptResult<Array> {
            let re = cached_regex(pattern)?;
            let mut out = Array::new();
            for caps in re.captures_iter(text).take(2000) {
                let mut groups = Array::new();
                for i in 0..caps.len() {
                    groups.push(caps.get(i).map(|m| m.as_str()).unwrap_or("").into());
                }
                out.push(groups.into());
            }
            Ok(out)
        },
    );
    // the first group of the first match, "" when there is none
    engine.register_fn("regex_group", |pattern: &str, text: &str| -> ScriptResult<String> {
        let re = cached_regex(pattern)?;
        Ok(re
            .captures(text)
            .and_then(|c| c.get(1).or_else(|| c.get(0)))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default())
    });
    engine.register_fn(
        "regex_replace_all",
        |pattern: &str, text: &str, rep: &str| -> ScriptResult<String> {
            Ok(cached_regex(pattern)?.replace_all(text, rep).into_owned())
        },
    );

    // utilities
    engine.register_fn("url_encode", |s: &str| urlencoding::encode(s).into_owned());
    engine.register_fn("html_unescape", |s: &str| html_unescape(s));
    engine.register_fn("format_size", |bytes: i64| format_size(bytes));
    engine.register_fn("parse_int_or", |value: Dynamic, default: i64| {
        to_int(&value).unwrap_or(default)
    });
    engine.register_fn("parse_float_or", |value: Dynamic, default: f64| {
        to_float(&value).unwrap_or(default)
    });
    engine.register_fn("log", |s: &str| log::info!("[extension] {}", s));
    // debrid extensions wait for their service to fetch a torrent. capped, since a sleeping
    // script holds a thread
    engine.register_fn("sleep_ms", |ms: i64| {
        let capped = ms.clamp(0, 15_000) as u64;
        std::thread::sleep(std::time::Duration::from_millis(capped));
    });

    engine.register_fn("parse_size", |s: &str| parse_size(s) as i64);
    engine.register_fn("parse_date", |s: &str| optional(parse_date(s)));
    engine.register_fn("info_hash", |magnet: &str| {
        optional(magnet::extract_info_hash(magnet))
    });
    engine.register_fn("magnet_from_hash", |hash: &str, name: &str| magnet_from_hash(hash, name));
    engine.register_fn("magnet_from_hash", |hash: &str| magnet_from_hash(hash, ""));

    // the same release parser magnolia runs on every result, for scripts that
    // want to filter on it. results are parsed anyway, so scripts needn't call it.
    engine.register_fn("parse_release", |title: &str| -> Dynamic {
        rhai::serde::to_dynamic(parse_release(title)).unwrap_or(Dynamic::UNIT)
    });
    // the older, smaller form of parse_release
    engine.register_fn("parse_title_meta", |title: &str| -> RhaiMap {
        let info = parse_release(title);
        let mut map = RhaiMap::new();
        map.insert("season".into(), optional(info.season.map(i64::from)));
        map.insert("episode".into(), optional(info.episode.map(i64::from)));
        map.insert("quality".into(), optional(info.resolution));
        map.insert("encode".into(), optional(info.video_codec));
        map.insert("is_batch".into(), info.is_batch.into());
        map.insert("audio_codec".into(), optional(info.audio_codec));
        map
    });
}

fn optional<T: Into<Dynamic>>(value: Option<T>) -> Dynamic {
    value.map_or(Dynamic::UNIT, Into::into)
}

fn to_int(value: &Dynamic) -> Option<i64> {
    if let Ok(int) = value.as_int() {
        return Some(int);
    }
    if let Ok(float) = value.as_float() {
        return Some(float as i64);
    }
    value.read_lock::<rhai::ImmutableString>()?.trim().parse().ok()
}

fn to_float(value: &Dynamic) -> Option<f64> {
    if let Ok(float) = value.as_float() {
        return Some(float);
    }
    if let Ok(int) = value.as_int() {
        return Some(int as f64);
    }
    value.read_lock::<rhai::ImmutableString>()?.trim().parse().ok()
}

fn cached_regex(pattern: &str) -> Result<Regex, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Regex>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    let mut guard = cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(re) = guard.get(pattern) {
        return Ok(re.clone());
    }
    let re = Regex::new(pattern).map_err(|e| format!("invalid regex '{}': {}", pattern, e))?;
    guard.insert(pattern.to_string(), re.clone());
    Ok(re)
}

pub(super) fn format_size(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    if bytes >= 1_073_741_824.0 {
        format!("{:.2} GB", bytes / 1_073_741_824.0)
    } else if bytes >= 1_048_576.0 {
        format!("{:.2} MB", bytes / 1_048_576.0)
    } else {
        format!("{:.2} KB", bytes / 1024.0)
    }
}

pub(super) fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// a magnet for a bare info hash, named and with public trackers.
pub(super) fn magnet_from_hash(hash: &str, name: &str) -> String {
    let mut link = format!("magnet:?xt=urn:btih:{}", hash.trim());
    if !name.is_empty() {
        link.push_str("&dn=");
        link.push_str(&urlencoding::encode(name));
    }
    for tracker in DEFAULT_TRACKERS {
        link.push_str("&tr=");
        link.push_str(&urlencoding::encode(tracker));
    }
    link
}
