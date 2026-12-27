import { planQuickPlay, preparePlayback, prepareSavedPlayback } from "../api/backend";
import { emitAppEvent } from "../app/events";
import { connection } from "../offline/connection.svelte";
import { nextDownload } from "../offline/nextDownload";
import type { PlaybackPlan, WatchProgressEntry } from "../types/backend";
import type { Download } from "../types/downloads";
import type { PlaybackSource, PlaybackTarget, PlayerRequest } from "../types/player";
import type { MediaItem } from "../types/tmdb";
import { mediaTitle, mediaTypeOf } from "../utils/media";
import { playback } from "./playbackSession.svelte";

/** plays a chosen file, showing the loading screen from the first moment */
export async function startPlayback(target: PlaybackTarget, source: PlaybackSource) {
  const attempt = playback.begin(target, () => startPlayback(target, source));
  try {
    const plan = await preparePlayback(target, source);
    if (playback.isCurrent(attempt)) await playback.open(playerRequest(target, plan), attempt);
  } catch (error) {
    console.error("failed to prepare playback:", error);
    if (playback.isCurrent(attempt)) {
      playback.fail("This torrent couldn't be started. It may have been removed or have no seeders left.");
    }
  }
}

/** continues a title from its tile. the title page takes over when a source has to be picked first */
export async function quickPlay(item: MediaItem, progress: WatchProgressEntry | null) {
  const mediaType = mediaTypeOf(item);
  const media = { ...item, id: Number(item.id), media_type: mediaType };
  if (connection.offline) {
    const download = nextDownload(media.id, mediaType);
    if (download) await playDownload(download);
    else emitAppEvent("openMediaDetail", media);
    return;
  }
  try {
    const plan = await planQuickPlay(media.id, mediaType);
    if (plan) {
      const target = { media, mediaType, season: plan.season, episode: plan.episode };
      emitAppEvent("openVideoPlayer", playerRequest(target, plan));
      return;
    }
  } catch (error) {
    console.warn("quick play failed, opening the title page instead:", error);
  }
  emitAppEvent("openMediaDetail", { ...media, autoPlay: true, resumeProgress: progress });
}

export function playDownload({ media_id, media_type: mediaType, media, season, episode }: Download) {
  const isMovie = mediaType === "movie";
  return playRemembered({
    media: { ...media, id: media_id, media_type: mediaType },
    mediaType,
    season: isMovie ? null : season,
    episode: isMovie ? null : episode,
  });
}

/** plays the download or the saved source. the title page takes over when there is neither */
export async function playRemembered(target: PlaybackTarget) {
  const { media, mediaType, season, episode } = target;
  const attempt = playback.begin(target, () => playRemembered(target));
  try {
    const plan = await prepareSavedPlayback(media.id, mediaType, season, episode);
    if (!playback.isCurrent(attempt)) return;
    if (plan) {
      await playback.open(playerRequest(target, plan), attempt);
      return;
    }
    playback.close();
    const resumeProgress = season && episode ? { currentSeason: season, currentEpisode: episode, currentTimestamp: 0 } : null;
    emitAppEvent("openMediaDetail", { ...media, media_type: mediaType, autoPlay: true, resumeProgress });
  } catch (error) {
    console.error("failed to prepare playback:", error);
    if (playback.isCurrent(attempt)) playback.fail("This couldn't be started. Its torrent may have no seeders left.");
  }
}

function playerRequest({ media, mediaType, season, episode }: PlaybackTarget, plan: PlaybackPlan): PlayerRequest {
  const name = mediaTitle(media);
  return {
    title: mediaType === "movie" ? name : `${name} - S${season}E${episode}`,
    metadata: media,
    handleId: plan.handle_id,
    fileIndex: plan.file_index,
    magnetLink: plan.magnet_link,
    savedFileUrl: plan.saved_file_url,
    initialTimestamp: plan.initial_timestamp,
    mediaId: media.id,
    mediaType,
    seasonNum: season,
    episodeNum: episode,
  };
}
