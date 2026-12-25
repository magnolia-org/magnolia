import { getStreamingClient, getStreamStatus, prepareStream, resolveDebridStream } from "../api/backend";
import type { StreamingClient } from "../types/backend";
import type { MediaType } from "../types/tmdb";
import { playback } from "./playbackSession.svelte";

// checked often, so playback starts as soon as the torrent is ready
const POLL_INTERVAL_MS = 250;
const NO_PEERS_TIMEOUT_MS = 60_000;

export interface StreamRequest {
  handleId: number | null;
  fileIndex: number | null;
  magnetLink: string | null;
  savedFileUrl: string | null;
  mediaType: MediaType;
  season: number | null;
  episode: number | null;
  /** where playback resumes, from 0 to 1, so that part of the file is fetched first */
  resumeFraction: number | null;
}

export interface ResolvedStream {
  url: string;
  isTorrent: boolean;
}

/** a failure whose message is meant for the user */
class StreamError extends Error {}

/**
 * waits until the stream can be opened, keeping the loading screen up to date.
 * null when it failed, which the loading screen then shows, or when `signal` aborted it
 */
export async function resolveStream(request: StreamRequest, signal: AbortSignal): Promise<ResolvedStream | null> {
  try {
    const stream = await findStream(request, signal);
    signal.throwIfAborted();
    playback.update({ stage: "starting" });
    return stream;
  } catch (error) {
    if (signal.aborted) return null;
    console.error("failed to resolve the stream:", error);
    playback.fail(error instanceof StreamError ? error.message : "This torrent couldn't be started.");
    return null;
  }
}

async function findStream(request: StreamRequest, signal: AbortSignal): Promise<ResolvedStream> {
  if (request.savedFileUrl) return { url: request.savedFileUrl, isTorrent: false };
  // the backend opened the torrent itself, so no debrid service is involved
  if (request.handleId !== null) return resolveWithTorrent(request, signal);
  const client = await findStreamingClient();
  signal.throwIfAborted();
  return client ? resolveWithDebrid(client, request) : resolveWithTorrent(request, signal);
}

async function findStreamingClient(): Promise<StreamingClient | null> {
  try {
    return await getStreamingClient();
  } catch (error) {
    console.error("failed to read the streaming client:", error);
    return null;
  }
}

async function resolveWithDebrid(client: StreamingClient, request: StreamRequest): Promise<ResolvedStream> {
  const { name: service } = client;
  playback.update({ service });
  const { magnetLink } = request;
  if (!magnetLink) throw new StreamError("There is no source to play.");
  try {
    return { url: await resolveDebridStream(client, { ...request, magnetLink }), isTorrent: false };
  } catch (error) {
    throw new StreamError(`${service}: ${error}`);
  }
}

async function resolveWithTorrent(request: StreamRequest, signal: AbortSignal): Promise<ResolvedStream> {
  const { handleId, fileIndex, resumeFraction } = request;
  if (handleId === null || fileIndex === null) throw new StreamError("There is no source to play.");

  await prepareStream(handleId, fileIndex, resumeFraction);
  let lastSeenPeers = Date.now();
  while (!signal.aborted) {
    // the first polls can fail while the torrent still joins the session
    const status = await getStreamStatus(handleId, fileIndex).catch(() => null);
    signal.throwIfAborted();
    if (status?.url) return { url: status.url, isTorrent: true };

    if (status?.peers) lastSeenPeers = Date.now();
    if (Date.now() - lastSeenPeers > NO_PEERS_TIMEOUT_MS) {
      throw new StreamError("This torrent has no seeders right now, so it can't start.");
    }
    playback.update({
      stage: status?.peers ? "buffering" : "peers",
      peers: status?.peers ?? 0,
      speed: status?.download_speed ?? 0,
    });
    await new Promise((resolve) => setTimeout(resolve, POLL_INTERVAL_MS));
  }
  throw signal.reason;
}
