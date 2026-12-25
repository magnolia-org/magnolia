use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

use super::{SearchJob, SearchResult};
use crate::extensions::tracker::{self, TrackerSearch};
use crate::extensions::{run_blocking, LoadedExtension};

/// a slow tracker is reported as failed after this, so it can't hold the search up.
const TRACKER_TIMEOUT: Duration = Duration::from_secs(20);
/// how long a tracker's answers are used again, which makes reopening a search instant.
const CACHE_TTL: Duration = Duration::from_secs(10 * 60);
const CACHE_LIMIT: usize = 200;

/// runs tracker queries, remembers their answers and says when a search was cancelled.
pub struct SearchService {
    /// the id of the newest search
    newest: watch::Sender<u64>,
    cache: Mutex<HashMap<u64, CachedAnswer>>,
}

struct CachedAnswer {
    received: Instant,
    results: Vec<SearchResult>,
}

/// one query for one tracker.
pub(super) struct Job {
    pub tracker: LoadedExtension,
    pub search: TrackerSearch,
    pub info: SearchJob,
}

pub(super) struct JobOutcome {
    pub info: SearchJob,
    pub result: Result<Vec<SearchResult>, String>,
    pub cached: bool,
    pub elapsed: Duration,
}

impl SearchService {
    pub fn new() -> Self {
        Self { newest: watch::Sender::new(0), cache: Mutex::default() }
    }

    /// stops whatever search is running.
    pub fn cancel(&self) {
        self.newest.send_modify(|id| *id += 1);
    }

    /// the id of a new search, and a receiver that changes once it is cancelled.
    pub(super) fn begin(&self) -> (u64, watch::Receiver<u64>) {
        self.cancel();
        let cancelled = self.newest.subscribe();
        let id = *cancelled.borrow();
        (id, cancelled)
    }

    /// asks the tracker, unless its answer is still known. a query that times out goes on in the
    /// background and still fills the cache, so trying again is fast.
    pub(super) async fn run(self: Arc<Self>, job: Job) -> JobOutcome {
        let started = Instant::now();
        let Job { tracker, search, info } = job;
        let key = cache_key(&tracker, &search);
        if let Some(results) = self.cached(key) {
            return JobOutcome { info, result: Ok(results), cached: true, elapsed: Duration::ZERO };
        }
        let query = run_blocking(move || {
            let results = tracker::search(&tracker, &search)?;
            self.remember(key, results.clone());
            Ok(results)
        });
        let result = tokio::time::timeout(TRACKER_TIMEOUT, query)
            .await
            .unwrap_or_else(|_| Err(format!("timed out after {}s", TRACKER_TIMEOUT.as_secs())));
        JobOutcome { info, result, cached: false, elapsed: started.elapsed() }
    }

    fn cached(&self, key: u64) -> Option<Vec<SearchResult>> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache.get(&key).filter(|answer| answer.received.elapsed() < CACHE_TTL).map(|answer| answer.results.clone())
    }

    fn remember(&self, key: u64, results: Vec<SearchResult>) {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= CACHE_LIMIT {
            cache.retain(|_, answer| answer.received.elapsed() < CACHE_TTL);
        }
        if cache.len() >= CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, CachedAnswer { received: Instant::now(), results });
    }
}

impl Default for SearchService {
    fn default() -> Self {
        Self::new()
    }
}

/// everything that can change a tracker's answer, its script and settings included.
fn cache_key(tracker: &LoadedExtension, search: &TrackerSearch) -> u64 {
    let mut fields: Vec<_> = tracker.field_values.iter().collect();
    fields.sort();
    let mut hasher = DefaultHasher::new();
    (&tracker.id, &tracker.source, fields, format!("{search:?}")).hash(&mut hasher);
    hasher.finish()
}
