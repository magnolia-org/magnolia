<script lang="ts">
  import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { openExternalUrl } from "../api/backend";
  import Button from "../ui/Button.svelte";
  import Notice from "../ui/Notice.svelte";
  import Problem from "../ui/Problem.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import ExtensionRow from "./ExtensionRow.svelte";
  import { extensions } from "./extensionStore.svelte";
  import "../../styles/ui/search-field.css";
  import "../../styles/extensions/extensions-dialog.css";

  let { onclose }: { onclose: () => void } = $props();

  const GUIDE_URL = "https://github.com/magnolia-org/magnolia/wiki/Extensions";
  const SECTIONS = [
    { type: "tracker", label: "Trackers", icon: "ri-radar-line" },
    { type: "debrid", label: "Streaming clients", icon: "ri-cloud-line" },
    { type: "subtitles", label: "Subtitle sources", icon: "ri-closed-captioning-line" },
  ] as const;

  let link = $state("");
  let installing = $state(false);
  let problem = $state("");

  onMount(() => extensions.load());

  /** false when it failed, with the reason shown */
  async function attempt(action: Promise<void>, failure: string) {
    problem = "";
    try {
      await action;
      return true;
    } catch (error) {
      problem = `${failure} ${error}`;
      return false;
    }
  }

  async function install(action: Promise<void>) {
    installing = true;
    const installed = await attempt(action, "Couldn't install it.");
    installing = false;
    return installed;
  }

  async function installFromLink(event: SubmitEvent) {
    event.preventDefault();
    const url = link.trim();
    if (url && (await install(extensions.installFromUrl(url)))) link = "";
  }

  async function installFromFile() {
    const path = await openFileDialog({
      multiple: false,
      filters: [{ name: "Magnolia extensions", extensions: ["rhai"] }],
    });
    if (path) await install(extensions.installFromPath(path));
  }
</script>

<TitledDialog title="Extensions" width="620px" {onclose}>
  {#snippet actions()}
    <Button
      kind="bare"
      icon="ri-book-2-line"
      onclick={() => openExternalUrl(GUIDE_URL).catch((error) => console.error("failed to open the guide:", error))}
    >
      Guide
    </Button>
  {/snippet}

  {#snippet tools()}
    <div class="extension-tools">
      <form class="search-field" onsubmit={installFromLink}>
        <i class="ri-link" aria-hidden="true"></i>
        <input
          type="text"
          aria-label="Extension link"
          placeholder="Paste an extension link"
          spellcheck="false"
          disabled={installing}
          bind:value={link}
        />
        {#if link.trim()}
          <Button type="submit" kind="main" size="small" disabled={installing}>
            {installing ? "Installing" : "Install"}
          </Button>
        {/if}
      </form>
      <Button icon="ri-folder-open-line" disabled={installing} onclick={installFromFile}>From file</Button>
    </div>
    {#if problem}
      <div class="extension-problem"><Problem text={problem} ondismiss={() => (problem = "")} /></div>
    {/if}
  {/snippet}

  {#each SECTIONS as { type, label, icon } (type)}
    {const items = $derived(extensions.ofType(type))}
    {#if items.length > 0}
      <h3 class="extension-section"><i class={icon} aria-hidden="true"></i>{label}<small>{items.length}</small></h3>
      <ul class="extension-list">
        {#each items as extension (extension.id)}<ExtensionRow {extension} {icon} {attempt} />{/each}
      </ul>
    {/if}
  {/each}
  {#if extensions.loaded && extensions.installed.length === 0}
    <Notice icon="ri-puzzle-line" title="No extensions" text="Paste a link above or pick a .rhai file to install one." />
  {/if}
</TitledDialog>
