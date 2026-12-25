export interface MpvTrack {
  id: number;
  track_type: "video" | "audio" | "sub";
  /** a language code, or empty */
  lang: string;
  title: string;
  selected: boolean;
  codec?: string | null;
  /** "stereo", "5.1(side)" and so on */
  demux_channels?: string | null;
  forced?: boolean | null;
  /** loaded from a file next to the video */
  external?: boolean | null;
  external_filename?: string | null;
}

export interface MpvChapter {
  time: number;
  title: string;
  is_skippable: boolean;
  is_ending: boolean;
}

/** a stretch of the video, in seconds */
export interface TimeRange {
  start: number;
  end: number;
}

/** events of the backend's mpv loop with what they carry */
export interface MpvEvents {
  "mpv-progress-update": {
    time_pos: number;
    duration: number;
    is_playing: boolean;
    is_buffering: boolean;
    is_seeking: boolean;
  };
  "mpv-seekable-ranges": TimeRange[];
  "mpv-tracks-update": MpvTrack[];
  "mpv-chapters-update": MpvChapter[];
  /** why the file was closed: "eof" at its end, "error", or "stop" */
  "mpv-end-file": string;
  /** the credits started or the file ended, as decided by the backend */
  "mpv-playback-completed": null;
  /** the backend moved the subtitles to where people speak */
  "subtitles-synced": null;
  file_loaded: null;
  /** the video's size in pixels */
  resize_window: [width: number, height: number];
}
