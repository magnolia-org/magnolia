import { completeSavedImages, getUnsavedTitles, saveTitle } from "../api/backend";
import { findTitleLogo } from "../api/titleLogos";
import { shownCredits } from "../title/credits";
import type { SavedTitle } from "../types/downloads";
import type { MediaDetails, MediaType, SeasonDetails } from "../types/tmdb";
import { connection } from "./connection.svelte";
import { fetchSeason, fetchTitleDetails, forgetSavedTitles } from "./savedTitles";

let saving: Promise<void> = Promise.resolve();

/** keeps everything about the titles with downloads. what fails is tried again the next time */
export function saveMissingTitles(): Promise<void> {
  saving = saving.then(saveAll).catch((error) => console.error("failed to save downloaded titles:", error));
  return saving;
}

async function saveAll() {
  if (connection.offline) return;
  for (const { media_id: id, media_type: mediaType } of await getUnsavedTitles()) {
    try {
      await saveTitle(id, mediaType, await fetchEverything(id, mediaType));
    } catch (error) {
      console.warn(`failed to save title ${id}:`, error);
    }
  }
  forgetSavedTitles();
  await completeSavedImages();
}

async function fetchEverything(id: number, mediaType: MediaType): Promise<SavedTitle> {
  const [details, logo] = await Promise.all([fetchTitleDetails(id, mediaType), findTitleLogo(mediaType, id)]);
  const seasons = await Promise.all(
    (details.seasons ?? []).map(
      async ({ season_number: number }) => [number, withoutGuests(await fetchSeason(id, number))] as const,
    ),
  );
  return { details: withoutOtherTitles(details), seasons: Object.fromEntries(seasons), logo };
}

/** other titles can't be opened offline, so there is no point in keeping them */
function withoutOtherTitles(details: MediaDetails): MediaDetails {
  const { recommendations, similar, images, videos, credits, aggregate_credits, ...rest } = details as MediaDetails &
    Record<"images" | "videos", unknown>;
  return { ...rest, credits: shownCredits(details) };
}

/** nothing shows them, and they make up most of a season */
function withoutGuests({ episodes }: SeasonDetails): SeasonDetails {
  return {
    episodes: episodes.map((episode) => {
      const { guest_stars, ...rest } = episode as typeof episode & { guest_stars?: unknown };
      return rest;
    }),
  };
}
