<script lang="ts">
  import "../../styles/ui/search-field.css";

  let { value = $bindable(), placeholder }: { value: string; placeholder: string } = $props();

  function clearOnEscape(event: KeyboardEvent) {
    if (event.key === "Escape") value = "";
  }
</script>

<label class="search-field">
  <i class="ri-search-line" aria-hidden="true"></i>
  <input type="text" {placeholder} aria-label={placeholder} bind:value onkeydown={clearOnEscape} />
  {#if value}
    <button type="button" aria-label="Clear" onclick={() => (value = "")}>
      <i class="ri-close-line" aria-hidden="true"></i>
    </button>
  {/if}
</label>
