//! one search, from its request to the ranked results.

use futures_util::stream::{FuturesUnordered, StreamExt};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::groups::{build_group_passes, WantedEpisodes};
use super::passes::{build_anime_passes, build_passes, normalize_query, SearchPass};
use super::ranking::{rank_result, RankContext};
use super::release::normalize_name;
use super::service::{Job, JobOutcome};
use super::{looks_like_anime, PassKind, SearchEvent, SearchJob, SearchResult, TorrentSearchRequest, TorrentSearchResponse};
use crate::anime::{AnimeEpisode, ShowLayout, TmdbEpisode};
use crate::dates::parse_ymd;
use crate::extensions::manifest::ExtensionType;
use crate::extensions::tracker::TrackerSearch;
use crate::extensions::LoadedExtension;
use crate::Core;

/// anime trackers finding fewer than this also get the general trackers searched, so one stray hit
/// (a dvd rip of the movie) can't hide every real release of the episode.
const MIN_ANIME_RESULTS: usize = 5;
/// a movie search by name and year finding fewer than this also searches the bare name.
const MIN_MOVIE_RESULTS: usize = 10;
/// anilist answers in well under a second. past this the search goes ahead without it.
const ANIME_LOOKUP_TIMEOUT: Duration = Duration::from_secs(4);

/// what is being looked for.
struct Target {
    request: TorrentSearchRequest,
    /// the title, or what the user typed instead
    query: String,
    is_typed: bool,
    /// the query without punctuation trackers trip over
    base: String,
    is_movie: bool,
    is_anime: bool,
    season: Option<u32>,
    episode: Option<u32>,
    anime: Option<AnimeEpisode>,
    anime_layout: ShowLayout,
    wanted: WantedEpisodes,
}

/// jobs that only run while the search has fewer results than `below`.
struct Stage {
    jobs: Vec<Job>,
    below: usize,
    reason: &'static str,
}

/// the results so far, one per torrent.
struct Results {
    by_key: HashMap<String, SearchResult>,
    ranking: RankContext,
}

impl Core {
    /// stops the running search and drops what it would still find.
    pub fn cancel_torrent_search(&self) {
        self.search.cancel();
    }

    /// `search_torrents_streaming` without the progress events.
    pub async fn search_torrents(&self, request: TorrentSearchRequest) -> TorrentSearchResponse {
        self.search_torrents_streaming(request, |_| {}).await
    }

    /// sends every query to every chosen tracker at once, and hands ranked results to `emit` as
    /// each one answers. starting a search cancels the one before it.
    pub async fn search_torrents_streaming(
        &self,
        request: TorrentSearchRequest,
        emit: impl Fn(SearchEvent) + Send + Sync,
    ) -> TorrentSearchResponse {
        let started = Instant::now();
        let (search_id, mut newest_search) = self.search.begin();
        let target = self.search_target(request).await;
        let media_type = target.media_type().to_string();
        let mut stages = self.search_stages(&target).into_iter();
        let mut results = Results { by_key: HashMap::new(), ranking: target.rank_context() };

        // the first stage always counts as started, even if no tracker could take any of it
        let first_jobs = stages.next().map(|stage| stage.jobs).unwrap_or_default();
        log::info!("search {search_id} for '{}' ({media_type}): {} queries", target.base, first_jobs.len());
        emit(SearchEvent::Started {
            search_id,
            query: target.query.clone(),
            media_type: media_type.clone(),
            anime: target.anime.clone(),
            jobs: infos(&first_jobs),
        });

        let mut running = FuturesUnordered::new();
        running.extend(first_jobs.into_iter().map(|job| self.search.clone().run(job)));
        let mut cancelled = false;
        let mut groups_searched = target.request.wanted.len() < 2;
        loop {
            if running.is_empty() {
                let too_few = |stage: &Stage| results.by_key.len() < stage.below && !stage.jobs.is_empty();
                let next = stages.find(too_few).or_else(|| {
                    let is_first_time = !std::mem::replace(&mut groups_searched, true);
                    is_first_time.then(|| self.group_stage(&target, &results)).filter(|stage| !stage.jobs.is_empty())
                });
                let Some(stage) = next else { break };
                log::info!("search {search_id}: {}", stage.reason);
                let jobs = infos(&stage.jobs);
                emit(SearchEvent::JobsAdded { search_id, reason: stage.reason.to_string(), jobs });
                running.extend(stage.jobs.into_iter().map(|job| self.search.clone().run(job)));
            }
            tokio::select! {
                Some(outcome) = running.next() => {
                    let (changed, finished) = self.take_outcome(search_id, outcome, &mut results);
                    if !changed.is_empty() {
                        emit(SearchEvent::Results { search_id, results: changed });
                    }
                    emit(finished);
                }
                _ = newest_search.changed() => {
                    cancelled = true;
                    break;
                }
            }
        }

        let results = results.into_ranked();
        let elapsed_ms = started.elapsed().as_millis() as u64;
        let ending = if cancelled { "cancelled" } else { "done" };
        log::info!("search {search_id} {ending}: {} results in {elapsed_ms} ms", results.len());
        emit(SearchEvent::Finished { search_id, total: results.len(), elapsed_ms, cancelled });
        TorrentSearchResponse { search_id, query: target.query, media_type, anime: target.anime, results }
    }

    /// files what a tracker answered. returns the results it changed, and the event that it is done.
    fn take_outcome(&self, search_id: u64, outcome: JobOutcome, results: &mut Results) -> (Vec<SearchResult>, SearchEvent) {
        let JobOutcome { info, result, cached, elapsed } = outcome;
        let error = result.as_ref().err().cloned();
        let found = result.unwrap_or_default();
        let count = found.len();
        let elapsed_ms = elapsed.as_millis() as u64;
        match &error {
            Some(e) => log::warn!("search {search_id}: {} failed for '{}': {e}", info.tracker_id, info.query),
            None => log::info!(
                "search {search_id}: {} found {count} for '{}' in {elapsed_ms} ms",
                info.tracker_id,
                info.query
            ),
        }
        self.torrents.remember_download_links(&found);
        let changed = results.add(found);
        (changed, SearchEvent::JobFinished { search_id, job: info, count, error, elapsed_ms, cached })
    }

    async fn search_target(&self, request: TorrentSearchRequest) -> Target {
        let is_movie = request.media_type == "movie";
        let language = request.original_language.as_deref();
        let is_anime = match request.tmdb_id {
            Some(id) => self.is_anime(id, Some(&request.media_type), &request.genre_ids, language),
            None => looks_like_anime(&request.genre_ids, language),
        };
        // searching again sends the shown query back, so it only counts as typed once it differs
        let is_same = |a: &str, b: &str| normalize_query(a).to_lowercase() == normalize_query(b).to_lowercase();
        let typed = request
            .query
            .as_deref()
            .map(str::trim)
            .filter(|query| !query.is_empty() && !is_same(query, &request.title));
        let query = typed.unwrap_or(&request.title).to_string();
        let (season, episode) = if is_movie { (None, None) } else { (request.season, request.episode) };

        let mut target = Target {
            base: normalize_query(&query),
            is_typed: typed.is_some(),
            query,
            is_movie,
            is_anime,
            season,
            episode,
            anime: None,
            anime_layout: ShowLayout::default(),
            wanted: WantedEpisodes::default(),
            request,
        };
        if let Some((anime, layout)) = self.find_anime_episode(&target).await {
            log::info!("tmdb s{season:?}e{episode:?} is '{}' episode {}", anime.title, anime.episode);
            target.anime = Some(anime);
            target.anime_layout = layout;
        }
        let numbering = target.request.tmdb_id.filter(|_| is_anime).and_then(|id| self.anime_db.numbering(id));
        target.wanted = WantedEpisodes::new(&target.request.wanted, numbering.as_ref());
        target
    }

    async fn find_anime_episode(&self, target: &Target) -> Option<(AnimeEpisode, ShowLayout)> {
        if !target.is_anime {
            return None;
        }
        let request = &target.request;
        let episode = TmdbEpisode {
            season: target.season.filter(|season| *season > 0)?,
            episode: target.episode.filter(|episode| *episode > 0)?,
            season_episode_counts: request.season_episode_counts.clone(),
            air_date: request.episode_air_date.as_deref().and_then(parse_ymd),
        };
        tokio::time::timeout(ANIME_LOOKUP_TIMEOUT, self.anime_episode(request.tmdb_id?, &episode)).await.ok()?
    }

    fn search_stages(&self, target: &Target) -> Vec<Stage> {
        let (selected, fallback) = self.trackers_for(target);
        let mut stages =
            vec![Stage { jobs: target.jobs(&selected, &target.passes()), below: usize::MAX, reason: "" }];
        if target.is_movie && target.release_year().is_some() {
            stages.push(Stage {
                jobs: target.jobs(&selected, &build_passes(&target.base, true, None, None, None)),
                below: MIN_MOVIE_RESULTS,
                reason: "few results with the release year, searching the name alone",
            });
        }
        if !fallback.is_empty() {
            stages.push(Stage {
                jobs: target.jobs(&fallback, &target.general_passes()),
                below: MIN_ANIME_RESULTS,
                reason: "few anime results, adding the general trackers",
            });
        }
        stages
    }

    /// looks for the episodes missing from groups that released some of them, on the trackers that
    /// take any words. the others listed all they have for the show already.
    fn group_stage(&self, target: &Target, results: &Results) -> Stage {
        let passes = build_group_passes(results.by_key.values(), target.request.wanted.len());
        let (mut trackers, _) = self.trackers_for(target);
        trackers.retain(|tracker| tracker.manifest.supports_kind(PassKind::Episode));
        let mut jobs = target.jobs(&trackers, &passes);
        for job in &mut jobs {
            job.search.title = job.search.query.clone();
            // trackers would search for the names of the anime instead
            job.search.anime = None;
        }
        Stage { jobs, below: usize::MAX, reason: "looking for more episodes from the same groups" }
    }

    /// the trackers to search first, and those to fall back to for an anime in auto mode.
    fn trackers_for(&self, target: &Target) -> (Vec<LoadedExtension>, Vec<LoadedExtension>) {
        let trackers = self.extensions.enabled(ExtensionType::Tracker);
        let chosen = target.request.trackers.clone().unwrap_or_else(|| self.settings.get().tracker_preference);
        if !chosen.is_empty() {
            return (trackers.into_iter().filter(|tracker| chosen.contains(&tracker.id)).collect(), Vec::new());
        }
        let (for_anime, general): (Vec<_>, Vec<_>) =
            trackers.into_iter().partition(|tracker| tracker.manifest.is_anime == Some(true));
        if target.is_anime { (for_anime, general) } else { (general, Vec::new()) }
    }
}

impl Target {
    fn media_type(&self) -> &'static str {
        match (self.is_anime, self.is_movie) {
            (true, _) => "anime",
            (_, true) => "movie",
            _ => "tv",
        }
    }

    /// the year to search with. a typed query is sent as typed.
    fn release_year(&self) -> Option<u32> {
        self.request.release_year.filter(|_| !self.is_typed)
    }

    fn passes(&self) -> Vec<SearchPass> {
        match &self.anime {
            Some(anime) if !self.is_typed => build_anime_passes(anime),
            _ => self.general_passes(),
        }
    }

    /// the queries in tmdb's numbering, which every tracker but the anime ones goes by.
    fn general_passes(&self) -> Vec<SearchPass> {
        build_passes(&self.base, self.is_movie, self.release_year(), self.season, self.episode)
    }

    fn jobs(&self, trackers: &[LoadedExtension], passes: &[SearchPass]) -> Vec<Job> {
        let supported = |tracker: &LoadedExtension, pass: &&SearchPass| tracker.manifest.supports_kind(pass.kind);
        trackers
            .iter()
            .flat_map(|tracker| {
                passes.iter().filter(|pass| supported(tracker, pass)).map(|pass| self.job(tracker, pass))
            })
            .collect()
    }

    fn job(&self, tracker: &LoadedExtension, pass: &SearchPass) -> Job {
        let manifest = &tracker.manifest;
        Job {
            info: SearchJob {
                tracker_id: tracker.id.clone(),
                tracker: manifest.tracker_name.as_ref().unwrap_or(&manifest.name).clone(),
                kind: pass.kind,
                query: pass.query.clone(),
            },
            search: TrackerSearch {
                query: pass.query.clone(),
                kind: pass.kind,
                title: self.base.clone(),
                anime: self.anime.clone(),
                year: self.request.release_year,
                media_type: Some(self.media_type().to_string()),
                imdb_id: self.request.imdb_id.clone(),
                season: self.season,
                episode: self.episode,
            },
            tracker: tracker.clone(),
        }
    }

    fn rank_context(&self) -> RankContext {
        RankContext {
            is_movie: self.is_movie,
            is_anime: self.is_anime,
            title: normalize_name(&self.base),
            release_year: self.request.release_year,
            season: self.season,
            episode: self.episode,
            alt_titles: self.anime.iter().flat_map(|anime| &anime.titles).map(|title| normalize_name(title)).collect(),
            anime: self.anime.clone(),
            anime_layout: self.anime_layout.clone(),
            wanted: self.wanted.clone(),
        }
    }
}

impl Results {
    /// ranks what a tracker found and folds duplicates together. returns what is new or changed.
    fn add(&mut self, found: Vec<SearchResult>) -> Vec<SearchResult> {
        let mut changed = Vec::new();
        for mut result in found {
            result.providers = vec![result.provider.clone()];
            match self.by_key.entry(result.key()) {
                Entry::Occupied(mut known) => {
                    if known.get_mut().merge(result) {
                        rank_result(known.get_mut(), &self.ranking);
                        changed.push(known.get().clone());
                    }
                }
                Entry::Vacant(slot) => {
                    rank_result(&mut result, &self.ranking);
                    changed.push(slot.insert(result).clone());
                }
            }
        }
        changed
    }

    /// best first.
    fn into_ranked(self) -> Vec<SearchResult> {
        let mut results: Vec<_> = self.by_key.into_values().collect();
        results.sort_by(|a, b| b.relevance.total_cmp(&a.relevance));
        results
    }
}

fn infos(jobs: &[Job]) -> Vec<SearchJob> {
    jobs.iter().map(|job| job.info.clone()).collect()
}
