<script lang="ts">
  import { untrack } from "svelte";
  import { emitAppEvent } from "../app/events";
  import type { MediaItem } from "../types/tmdb";
  import { connection } from "../offline/connection.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import { isMacOS } from "../utils/platform";
  import SearchPanel from "./SearchPanel.svelte";
  import { TitleSearch } from "./titleSearch.svelte";
  import "../../styles/ui/search-field.css";
  import "../../styles/search/search-bar.css";

  let { open = $bindable(false) }: { open?: boolean } = $props();

  const placeholder = $derived(connection.offline ? "Search your downloads" : "Search movies and shows");
  const LIST_ID = "search-list";

  const search = new TitleSearch();
  let bar: HTMLElement;
  let input: HTMLInputElement;
  let focused = $state(false);

  $effect(() => {
    open = focused && (!search.showsRecent || search.rows.length > 0);
  });

  $effect(() => {
    void connection.offline;
    // what was found so far came from the other place
    untrack(() => search.query && search.retry());
  });

  function close() {
    focused = false;
    if (search.showsRecent) search.highlighted = -1;
    input.blur();
  }

  function openTitle(title: MediaItem) {
    search.recent.add(title);
    emitAppEvent("openMediaDetail", title);
    close();
  }

  function searchFor(query: string) {
    search.type(query);
    input.focus({ preventScroll: true });
  }

  function confirm() {
    // the rows still belong to the previous query while a search runs
    if (search.running) return;
    const title = search.rows[search.highlighted];
    if (title) openTitle(title);
    else if (search.shorterQuery) searchFor(search.shorterQuery);
    else if (search.outcome === "failed") search.retry();
  }

  function handleKeydown(event: KeyboardEvent) {
    // enter and the arrows belong to the input method while it composes a word
    if (event.isComposing) return;
    const action = {
      ArrowDown: () => search.moveHighlight(1),
      ArrowUp: () => search.moveHighlight(-1),
      Enter: confirm,
      Escape: close,
    }[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  }

  function focusOnShortcut(event: KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "k") return;
    event.preventDefault();
    input.focus({ preventScroll: true });
    input.select();
  }

  function closeOnFocusLoss(event: FocusEvent) {
    // the input keeps the focus when the whole window loses it
    const windowLeft = document.activeElement === input;
    if (!windowLeft && !bar.contains(event.relatedTarget as Node | null)) focused = false;
  }
</script>

<svelte:window onkeydown={focusOnShortcut} />

<div class={["search-bar", { open }]} bind:this={bar} onfocusout={closeOnFocusLoss}>
  <!-- a click here takes the focus off the search, which closes it -->
  <div class="search-dim"></div>
  <label class="search-field">
    <i class="ri-search-line" aria-hidden="true"></i>
    <input
      type="text"
      role="combobox"
      {placeholder}
      aria-label={placeholder}
      aria-expanded={open}
      aria-controls={LIST_ID}
      aria-autocomplete="list"
      aria-activedescendant={open && search.highlighted >= 0 ? `${LIST_ID}-${search.highlighted}` : undefined}
      autocomplete="off"
      spellcheck="false"
      bind:this={input}
      bind:value={() => search.query, (query) => search.type(query)}
      onfocus={() => (focused = true)}
      onkeydown={handleKeydown}
    />
    <KeyHint key={focused ? "Esc" : isMacOS ? "⌘K" : "Ctrl K"} />
    {#if search.running}<span class="search-progress" role="progressbar" aria-label="Searching"></span>{/if}
  </label>
  <SearchPanel {search} {open} listId={LIST_ID} onopentitle={openTitle} onsearch={searchFor} />
</div>
