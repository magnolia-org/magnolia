<script lang="ts">
  import FileDialog from "../sources/FileDialog.svelte";
  import SourceDialog from "../sources/SourceDialog.svelte";
  import ErrorDialog from "../ui/ErrorDialog.svelte";
  import type { SourcePicker } from "./sourcePicker.svelte";
  import type { TitleState } from "./titleState.svelte";

  let { title, picker }: { title: TitleState; picker: SourcePicker } = $props();
</script>

{#if picker.search && picker.target}
  <SourceDialog {title} {picker} search={picker.search} target={picker.target} />
{/if}

{#if picker.fileDialog && picker.target}
  <FileDialog
    {title}
    target={picker.target}
    files={picker.fileDialog.files}
    downloading={picker.toDownload.length > 0}
    onconfirm={(assignments) => picker.confirmFiles(assignments)}
    onclose={() => picker.closeFiles()}
  />
{/if}

{#if picker.error}
  <ErrorDialog {...picker.error} onclose={() => picker.dismissError()} />
{/if}
