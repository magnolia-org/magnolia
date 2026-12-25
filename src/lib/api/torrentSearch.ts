import { invoke, Channel } from "@tauri-apps/api/core";
import type {
  SearchEvent,
  SearchJob,
  SearchSnapshot,
  TorrentResult,
  TorrentSearchRequest,
  TorrentSearchResponse,
} from "../types/search";

export interface TorrentSearch {
  promise: Promise<TorrentSearchResponse>;
  cancel: () => Promise<unknown>;
}

export function resultKey(result: TorrentResult): string {
  return result.info_hash || result.magnet_link;
}

/**
 * runs a search and calls `onUpdate` with everything found so far, at most once a frame.
 * the backend cancels whatever search was running before this one
 */
export function startTorrentSearch(
  request: TorrentSearchRequest,
  onUpdate: (snapshot: SearchSnapshot) => void,
): TorrentSearch {
  const snapshot: Omit<SearchSnapshot, "results"> = {
    query: "",
    mediaType: "",
    note: "",
    anime: null,
    jobs: [],
    done: false,
  };
  let searchId: number | null = null;
  let results = new Map<string, TorrentResult>();
  let updateScheduled = false;

  function publish() {
    updateScheduled = false;
    onUpdate({ ...snapshot, jobs: [...snapshot.jobs], results: [...results.values()] });
  }

  function schedulePublish() {
    if (updateScheduled) return;
    updateScheduled = true;
    requestAnimationFrame(publish);
  }

  function addJobs(jobs: Pick<SearchJob, "tracker_id" | "tracker" | "kind" | "query">[]) {
    for (const job of jobs) snapshot.jobs.push({ ...job, status: "running", count: 0, error: null });
  }

  function finishJob(event: Extract<SearchEvent, { type: "job_finished" }>) {
    const { job, count, error, cached, elapsed_ms } = event;
    const running = snapshot.jobs.find(
      (entry) =>
        entry.status === "running" &&
        entry.tracker_id === job.tracker_id &&
        entry.kind === job.kind &&
        entry.query === job.query,
    );
    if (running) Object.assign(running, { status: error ? "failed" : "done", count, error, cached, elapsed_ms });
  }

  const channel = new Channel<SearchEvent>();
  channel.onmessage = (event) => {
    if (searchId !== null && event.search_id !== searchId) return;
    switch (event.type) {
      case "started":
        searchId = event.search_id;
        snapshot.query = event.query;
        snapshot.mediaType = event.media_type;
        snapshot.anime = event.anime;
        addJobs(event.jobs);
        break;
      case "jobs_added":
        snapshot.note = event.reason;
        addJobs(event.jobs);
        break;
      case "results":
        for (const result of event.results) results.set(resultKey(result), result);
        break;
      case "job_finished":
        finishJob(event);
        break;
      case "finished":
        snapshot.done = true;
        break;
    }
    schedulePublish();
  };

  const promise = invoke<TorrentSearchResponse>("search_torrents", { request, onEvent: channel }).then((response) => {
    // the final list is ranked and merged, so it replaces what streamed in
    results = new Map(response.results.map((result) => [resultKey(result), result]));
    snapshot.query = response.query;
    snapshot.mediaType = response.media_type;
    snapshot.done = true;
    publish();
    return response;
  });

  return { promise, cancel: () => invoke("cancel_torrent_search").catch(() => {}) };
}
