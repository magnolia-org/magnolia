import type { MediaType } from "../types/tmdb";

// keys of the watch progress map, shared with the backend

export function titleKey(id: number, mediaType: MediaType): string {
  return `${id}-${mediaType}`;
}

export function episodeKey(id: number, season: number, episode: number): string {
  return `${id}-tv-S${season}-E${episode}`;
}
