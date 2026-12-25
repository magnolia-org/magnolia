<script lang="ts">
  import QualityPlate from "../sources/QualityPlate.svelte";
  import Button from "../ui/Button.svelte";
  import type { SavedTorrent } from "./savedTorrents";
  import "../../styles/torrents/saved-torrent.css";

  interface Props {
    torrent: SavedTorrent;
    use: string;
    onreplace: () => void;
    onremove: () => void;
  }

  let { torrent, use, onreplace, onremove }: Props = $props();
</script>

<div class="saved-torrent">
  <QualityPlate resolution={torrent.resolution} size="small" />
  <div>
    <h4 title={torrent.name}>{torrent.name}</h4>
    <p>{use}</p>
  </div>
  <Button size="small" icon="ri-refresh-line" onclick={onreplace}>Replace</Button>
  <Button size="small" kind="danger" icon="ri-delete-bin-line" label="Remove torrent" onclick={onremove} />
</div>
