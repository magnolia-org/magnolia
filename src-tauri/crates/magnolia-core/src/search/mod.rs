//! searching trackers for something to play.

mod events;
mod groups;
pub mod magnet;
mod passes;
pub mod ranking;
pub mod release;
mod result;
mod run;
mod service;

pub use events::{SearchEvent, SearchJob, TorrentSearchRequest, TorrentSearchResponse};
pub use groups::{EpisodeId, WantedEpisodes};
pub use passes::PassKind;
pub use ranking::MatchKind;
pub use release::{normalize_name, parse_release, ReleaseInfo, Scope, Subtitles};
pub use result::SearchResult;
pub use service::SearchService;

/// tmdb's id for the animation genre.
const ANIMATION: u32 = 16;

/// tmdb calls every cartoon "animation" (genre 16), but anime trackers only carry japanese
/// animation; south park or arcane searched there turns up nothing useful. without a known
/// language the genre alone decides, as before.
pub fn looks_like_anime(genre_ids: &[u32], original_language: Option<&str>) -> bool {
    genre_ids.contains(&ANIMATION) && original_language.is_none_or(|lang| lang == "ja")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn western_animation_is_not_anime() {
        // south park, the simpsons, arcane: animation, but not for anime trackers
        assert!(!looks_like_anime(&[16, 35], Some("en")));
        assert!(!looks_like_anime(&[16, 10759], Some("fr")));
    }

    #[test]
    fn japanese_animation_is_anime() {
        assert!(looks_like_anime(&[16, 10759, 10765], Some("ja")));
    }

    #[test]
    fn unknown_language_falls_back_to_genre() {
        assert!(looks_like_anime(&[16], None));
        assert!(!looks_like_anime(&[18], None));
    }

    #[test]
    fn live_action_is_never_anime() {
        assert!(!looks_like_anime(&[18, 80], Some("ja")));
    }
}
