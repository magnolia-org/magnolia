<script lang="ts">
  import { settings } from "../stores/settingsStore.svelte";
  import Select from "../ui/Select.svelte";
  import { SIZE_OPTIONS } from "./sizeLimit";

  interface Props {
    label?: string;
    showLabel?: boolean;
    size?: "small" | "medium";
  }

  let { label = "Download size", showLabel, size }: Props = $props();
</script>

<Select
  {label}
  {showLabel}
  {size}
  menuWidth="240px"
  options={SIZE_OPTIONS}
  value={settings.values.download_size}
  onchange={(id) => settings.update({ download_size: id })}
/>
