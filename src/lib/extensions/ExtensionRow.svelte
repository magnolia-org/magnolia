<script lang="ts">
  import type { Extension } from "../types/backend";
  import Button from "../ui/Button.svelte";
  import ConfirmButton from "../ui/ConfirmButton.svelte";
  import Switch from "../ui/Switch.svelte";
  import ExtensionFields from "./ExtensionFields.svelte";
  import { extensions, missingField, originName, sourceUrl } from "./extensionStore.svelte";
  import "../../styles/extensions/extension-row.css";

  interface Props {
    extension: Extension;
    /** stands in for extensions without a picture */
    icon: string;
    /** runs something that can fail and shows why it did */
    attempt: (action: Promise<void>, failure: string) => Promise<boolean>;
  }

  let { extension, icon, attempt }: Props = $props();

  let expanded = $state(false);
  let updating = $state(false);

  const id = $derived(extension.id);
  const manifest = $derived(extension.manifest);
  const url = $derived(sourceUrl(extension));
  const origin = $derived(originName(extension));
  const missing = $derived(extension.enabled ? missingField(extension) : undefined);
  const picture = $derived(
    manifest.icon && (manifest.icon.startsWith("data:") ? manifest.icon : `data:image/png;base64,${manifest.icon}`),
  );
  const purpose = $derived.by(() => {
    if (manifest.type === "tracker") return manifest.is_anime ? "Used for anime" : "Used for movies and shows";
    if (manifest.type === "debrid") return "Streams without downloading";
    return manifest.can_auto_fetch ? "Searched automatically" : "Searched when you ask";
  });

  async function updateFrom(address: string) {
    updating = true;
    await attempt(extensions.installFromUrl(address), `Couldn't update ${manifest.name}.`);
    updating = false;
  }
</script>

<li class={["extension-row", { off: !extension.enabled }]}>
  <div class="extension-main">
    <div class="extension-picture">
      {#if picture}<img src={picture} alt="" />{:else}<i class={icon} aria-hidden="true"></i>{/if}
    </div>
    <div class="extension-text">
      <h4>{manifest.name}{#if manifest.version}<small>{manifest.version}</small>{/if}</h4>
      {#if missing}
        <p class="missing">{missing.label || missing.key} missing</p>
      {:else}
        <p>{purpose}{#if origin}<span title={extension.origin}>{origin}</span>{/if}</p>
      {/if}
    </div>
    <div class="extension-actions">
      {#if url}
        <Button
          kind="bare"
          size="small"
          icon="ri-refresh-line"
          label="Update from its link"
          disabled={updating}
          onclick={() => updateFrom(url)}
        />
      {/if}
      {#if manifest.fields.length > 0}
        <Button
          kind="bare"
          size="small"
          icon="ri-settings-4-line"
          label="{manifest.name} settings"
          aria-expanded={expanded}
          onclick={() => (expanded = !expanded)}
        />
      {/if}
      {#if origin}
        <ConfirmButton
          label="Remove"
          question="Remove?"
          onconfirm={() => attempt(extensions.remove(id), `Couldn't remove ${manifest.name}.`)}
        />
      {/if}
      <Switch
        label={manifest.name}
        checked={extension.enabled}
        onchange={(enabled) => attempt(extensions.setEnabled(id, enabled), `Couldn't change ${manifest.name}.`)}
      />
    </div>
  </div>
  {#if expanded}
    <ExtensionFields
      {extension}
      onsave={(values) => attempt(extensions.saveFields(id, values), "Couldn't save the settings.")}
    />
  {/if}
</li>
