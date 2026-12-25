<script lang="ts">
  import "../../styles/ui/search-field.css";
  import "../../styles/sources/query-field.css";

  interface Props {
    query: string;
    /** the query made from the title */
    originalQuery: string;
    /** the share of searches that are done, or null when none is running */
    progress: number | null;
    /** null goes back to the original query */
    onsearch: (query: string | null) => void;
  }

  let { query, originalQuery, progress, onsearch }: Props = $props();

  /** what is being typed, null to follow the query */
  let draft = $state<string | null>(null);

  const text = $derived(draft ?? query);

  function submit() {
    const words = draft?.trim();
    draft = null;
    if (words === undefined || words === query) return;
    onsearch(words === "" || words === originalQuery ? null : words);
  }
</script>

<form
  class={["search-field query-field", { busy: progress !== null }]}
  onsubmit={(event) => {
    event.preventDefault();
    submit();
  }}
>
  <i class="ri-search-line" aria-hidden="true"></i>
  <input
    type="text"
    aria-label="Search trackers"
    spellcheck="false"
    bind:value={() => text, (value) => (draft = value)}
    onblur={submit}
  />
  {#if text !== originalQuery}
    <button
      type="button"
      aria-label="Back to the original search"
      title="Back to the original search"
      onclick={() => {
        draft = null;
        if (query !== originalQuery) onsearch(null);
      }}
      onmousedown={(event) => event.preventDefault()}
    >
      <i class="ri-arrow-go-back-line" aria-hidden="true"></i>
    </button>
  {/if}
  <span
    class="query-field-progress"
    role="progressbar"
    aria-label="Trackers searched"
    aria-valuenow={Math.round((progress ?? 1) * 100)}
    style:--progress={progress ?? 1}
  ></span>
</form>
