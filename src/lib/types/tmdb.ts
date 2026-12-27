export type MediaType = "movie" | "tv";

export interface Tag {
  id: number;
  name: string;
}

export interface PagedResults<T> {
  results: T[];
  total_pages: number;
}

/** a title as it appears in lists, search results and saved items */
export interface MediaItem {
  id: number;
  media_type?: MediaType;
  title?: string;
  name?: string;
  overview?: string;
  poster_path?: string | null;
  backdrop_path?: string | null;
  release_date?: string;
  first_air_date?: string;
  vote_average?: number;
  vote_count?: number;
  popularity?: number;
  original_language?: string;
  genre_ids?: number[];
  genres?: Tag[];
  character?: string;
}

export interface SeasonSummary {
  season_number: number;
  episode_count?: number;
}

export interface CrewCredit {
  job: string;
  name: string;
}

export interface Episode {
  id: number;
  name: string;
  overview?: string;
  episode_number: number;
  season_number: number;
  air_date?: string | null;
  runtime?: number | null;
  still_path?: string | null;
  vote_average?: number;
  vote_count?: number;
  crew?: CrewCredit[];
}

export interface SeasonDetails {
  episodes: Episode[];
}

/** a cast or crew entry; aggregate credits list roles and jobs, plain credits a single one */
export interface CreditEntry {
  id: number;
  name: string;
  profile_path?: string | null;
  popularity?: number;
  character?: string;
  roles?: { character?: string }[];
  job?: string;
  jobs?: { job: string }[];
  episode_count?: number;
  total_episode_count?: number;
}

export interface Credits {
  cast?: CreditEntry[];
  crew?: CreditEntry[];
}

export interface MediaDetails extends MediaItem {
  tagline?: string;
  runtime?: number;
  status?: string;
  budget?: number;
  revenue?: number;
  number_of_seasons?: number;
  seasons?: SeasonSummary[];
  production_companies?: Tag[];
  networks?: Tag[];
  created_by?: CreditEntry[];
  credits?: Credits;
  aggregate_credits?: Credits;
  keywords?: { keywords?: Tag[]; results?: Tag[] };
  recommendations?: PagedResults<MediaItem>;
  similar?: PagedResults<MediaItem>;
}

export interface TitleLogo {
  file_path: string;
  iso_639_1: string | null;
  vote_average?: number;
  /** width divided by height */
  aspect_ratio: number;
}

/** the lettering that stands for a title's name on its tiles */
export interface ChosenLogo {
  file_path: string;
  aspect_ratio: number;
  /** black lettering that has to be drawn white over the art */
  invert: boolean;
}
