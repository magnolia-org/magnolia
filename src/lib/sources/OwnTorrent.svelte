<script lang="ts">
  import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
  import { openTorrentFile, parseMagnetLink } from "../api/backend";
  import type { TorrentResult } from "../types/search";
  import Button from "../ui/Button.svelte";
  import Popover from "../ui/Popover.svelte";
  import "../../styles/ui/search-field.css";
  import "../../styles/sources/own-torrent.css";

  let { onselect }: { onselect: (torrent: TorrentResult) => void } = $props();

  let link = $state("");
  let problem = $state("");

  /** hands over the torrent, or says why it can't be used */
  async function use(torrent: Promise<TorrentResult>) {
    problem = "";
    try {
      onselect(await torrent);
      return true;
    } catch (error) {
      problem = String(error);
      return false;
    }
  }

  async function pickFile() {
    const path = await openFileDialog({ multiple: false, filters: [{ name: "Torrents", extensions: ["torrent"] }] });
    return path ? use(openTorrentFile(path)) : false;
  }
</script>

<Popover align="end" width="360px" role="dialog">
  {#snippet trigger({ open, toggle })}
    <Button size="small" icon="ri-link" aria-haspopup="dialog" aria-expanded={open} onclick={toggle}>
      Use my own torrent
    </Button>
  {/snippet}
  {#snippet children({ close })}
    <form
      class="own-torrent"
      onsubmit={async (event) => {
        event.preventDefault();
        if (link.trim() && (await use(parseMagnetLink(link)))) close();
      }}
    >
      <strong>Use my own torrent</strong>
      <p>Paste a magnet link and press Enter, or pick a .torrent file from your computer.</p>
      <label class="search-field">
        <i class="ri-link" aria-hidden="true"></i>
        <input
          type="text"
          placeholder="magnet:?xt="
          aria-label="Magnet link"
          spellcheck="false"
          bind:value={link}
          oninput={() => (problem = "")}
        />
        {#if link}
          <button type="submit" aria-label="Use this link"><i class="ri-arrow-right-line" aria-hidden="true"></i></button>
        {/if}
      </label>
      {#if problem}<p class="own-torrent-problem" role="alert">{problem}</p>{/if}
      <Button icon="ri-folder-open-line" onclick={async () => (await pickFile()) && close()}>Pick a .torrent file</Button>
    </form>
  {/snippet}
</Popover>
