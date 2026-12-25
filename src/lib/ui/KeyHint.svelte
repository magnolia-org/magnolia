<script lang="ts">
  import "../../styles/ui/key-hint.css";

  let { key }: { key: string } = $props();
</script>

<kbd class="key-hint">{key}</kbd>
