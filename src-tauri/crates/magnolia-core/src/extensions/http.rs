//! the requests scripts make.

use reqwest::blocking::{Client, Response};
use reqwest::{header, Method, StatusCode};
use rhai::{Array, Dynamic, Map as RhaiMap};
use std::collections::HashMap;
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use super::host_api::ScriptResult;
use crate::net::{self, MEGABYTE};

const TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_RESPONSE_BYTES: usize = 32 * MEGABYTE;
/// how many requests one `http_get_all` call runs at a time.
const PARALLEL_REQUESTS: usize = 8;
/// how many requests one site gets at a time, across every running search. trackers like nyaa
/// turn away bursts.
const REQUESTS_PER_HOST: usize = 3;
/// how often a request is sent to a site that says it gets too many.
const RATE_LIMIT_TRIES: u64 = 4;
const MAX_RATE_LIMIT_WAIT_SECS: u64 = 5;
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

enum RequestError {
    /// the site wants fewer requests, and may have said for how many seconds
    RateLimited(Option<u64>),
    Failed(String),
}

pub(super) fn request(
    method: Method,
    url: &str,
    body: Option<&str>,
    headers: Option<&RhaiMap>,
) -> ScriptResult<String> {
    // error messages end up in the logs, and urls can hold api keys
    let shown_url = net::without_secrets(url);
    if !net::is_web_url(url) {
        return Err(format!("http: not a web address: {shown_url}").into());
    }
    let mut tries = 1;
    loop {
        let slot = HostSlot::take(url);
        match send(&method, url, body, headers) {
            Ok(text) => return Ok(text),
            Err(RequestError::Failed(e)) => return Err(format!("http: {shown_url}: {e}").into()),
            Err(RequestError::RateLimited(_)) if tries == RATE_LIMIT_TRIES => {
                return Err(format!("http: {shown_url} kept asking for fewer requests").into());
            }
            Err(RequestError::RateLimited(seconds)) => {
                drop(slot);
                let seconds = seconds.unwrap_or(tries).min(MAX_RATE_LIMIT_WAIT_SECS);
                log::info!("[extension] {shown_url} is rate limited, trying again in {seconds}s");
                thread::sleep(Duration::from_secs(seconds));
                tries += 1;
            }
        }
    }
}

/// the pages of all urls, in order. one that fails is empty, so it can't sink a whole search.
pub(super) fn get_all(urls: Array, headers: Option<&RhaiMap>) -> Array {
    let urls: Vec<String> = urls.into_iter().map(|url| url.to_string()).collect();
    let mut pages = vec![String::new(); urls.len()];
    for (urls, pages) in urls.chunks(PARALLEL_REQUESTS).zip(pages.chunks_mut(PARALLEL_REQUESTS)) {
        thread::scope(|scope| {
            for (url, page) in urls.iter().zip(pages) {
                scope.spawn(move || match request(Method::GET, url, None, headers) {
                    Ok(text) => *page = text,
                    Err(e) => log::info!("[extension] {e}"),
                });
            }
        });
    }
    pages.into_iter().map(Dynamic::from).collect()
}

fn send(method: &Method, url: &str, body: Option<&str>, headers: Option<&RhaiMap>) -> Result<String, RequestError> {
    let mut request = client().request(method.clone(), url);
    for (name, value) in headers.into_iter().flatten() {
        request = request.header(name.as_str(), value.to_string());
    }
    if let Some(body) = body {
        request = request.body(body.to_string());
    }
    let response = request.send().map_err(|e| RequestError::Failed(net::describe(e)))?;
    match response.status() {
        StatusCode::TOO_MANY_REQUESTS => {
            let seconds = response.headers().get(header::RETRY_AFTER);
            Err(RequestError::RateLimited(seconds.and_then(|value| value.to_str().ok()?.trim().parse().ok())))
        }
        status if !status.is_success() => Err(RequestError::Failed(format!("answered with {status}"))),
        _ => read_text(response).map_err(|e| RequestError::Failed(e.to_string())),
    }
}

/// decodes the page the way its content type says, since some trackers still don't use utf-8.
fn read_text(response: Response) -> std::io::Result<String> {
    let content_type = response.headers().get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok());
    let charset = content_type.and_then(|value| {
        let (_, charset) = value.split_once("charset=")?;
        encoding_rs::Encoding::for_label(charset.split(';').next()?.trim_matches(['"', ' ']).as_bytes())
    });
    let bytes = net::read_limited(response, MAX_RESPONSE_BYTES)?;
    Ok(charset.unwrap_or(encoding_rs::UTF_8).decode(&bytes).0.into_owned())
}

fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT)
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .expect("the http client's settings are valid")
    })
}

/// the right to send one request to a site, given back when dropped.
struct HostSlot {
    host: String,
}

fn busy_hosts() -> &'static (Mutex<HashMap<String, usize>>, Condvar) {
    static BUSY: OnceLock<(Mutex<HashMap<String, usize>>, Condvar)> = OnceLock::new();
    BUSY.get_or_init(Default::default)
}

impl HostSlot {
    /// waits until the site has a slot to spare.
    fn take(url: &str) -> Self {
        let host = url::Url::parse(url).ok().and_then(|url| url.host_str().map(String::from)).unwrap_or_default();
        let (busy, freed) = busy_hosts();
        let busy = busy.lock().unwrap_or_else(PoisonError::into_inner);
        let is_full = |busy: &mut HashMap<String, usize>| busy.get(&host).is_some_and(|n| *n >= REQUESTS_PER_HOST);
        let mut busy = freed.wait_while(busy, is_full).unwrap_or_else(PoisonError::into_inner);
        *busy.entry(host.clone()).or_default() += 1;
        drop(busy);
        Self { host }
    }
}

impl Drop for HostSlot {
    fn drop(&mut self) {
        let (busy, freed) = busy_hosts();
        if let Some(count) = busy.lock().unwrap_or_else(PoisonError::into_inner).get_mut(&self.host) {
            *count -= 1;
        }
        freed.notify_all();
    }
}
