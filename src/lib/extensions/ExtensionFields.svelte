<script lang="ts">
  import { untrack } from "svelte";
  import type { Extension } from "../types/backend";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import Switch from "../ui/Switch.svelte";
  import { fieldValues } from "./extensionStore.svelte";
  import "../../styles/ui/search-field.css";
  import "../../styles/extensions/extension-fields.css";

  interface Props {
    extension: Extension;
    onsave: (values: Record<string, string>) => Promise<boolean>;
  }

  let { extension, onsave }: Props = $props();

  const SAVED_NOTE_MS = 1500;

  const saved = $derived(fieldValues(extension));
  const draft = $state(untrack(() => fieldValues(extension)));
  const changed = $derived(Object.keys(draft).some((key) => draft[key] !== saved[key]));
  let justSaved = $state(false);

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!(await onsave({ ...draft }))) return;
    justSaved = true;
    setTimeout(() => (justSaved = false), SAVED_NOTE_MS);
  }
</script>

<form class="extension-fields" onsubmit={save}>
  {#each extension.manifest.fields as { key, label, type, hidden, placeholder, options } (key)}
    {const name = $derived(label || key)}
    {#if type === "checkbox"}
      <div class="extension-field inline">
        <span>{name}</span>
        <Switch label={name} checked={draft[key] === "true"} onchange={(checked) => (draft[key] = String(checked))} />
      </div>
    {:else if type === "select"}
      <div class="extension-field inline">
        <span>{name}</span>
        <Select
          size="small"
          label={name}
          options={(options ?? []).map((option) => ({ id: option, label: option }))}
          value={draft[key] ?? ""}
          onchange={(option) => (draft[key] = option)}
        />
      </div>
    {:else}
      <label class="extension-field">
        <span>{name}</span>
        <span class="search-field">
          {#if hidden}<i class="ri-lock-line" aria-hidden="true"></i>{/if}
          <input
            type={hidden ? "password" : "text"}
            inputmode={type === "number" ? "numeric" : undefined}
            placeholder={placeholder ?? ""}
            autocomplete="off"
            spellcheck="false"
            bind:value={draft[key]}
          />
        </span>
      </label>
    {/if}
  {/each}
  <Button type="submit" kind="main" disabled={!changed}>{justSaved && !changed ? "Saved" : "Save"}</Button>
</form>
