<script lang="ts">
  import Button from "./Button.svelte";

  interface Props {
    label: string;
    /** what the button turns into after the first click */
    question: string;
    icon?: string;
    onconfirm: () => void;
  }

  let { label, question, icon = "ri-delete-bin-line", onconfirm }: Props = $props();

  const FORGET_AFTER_MS = 3000;

  let asking = $state(false);

  $effect(() => {
    if (!asking) return;
    const timer = setTimeout(() => (asking = false), FORGET_AFTER_MS);
    return () => clearTimeout(timer);
  });
</script>

{#if asking}
  <Button kind="danger" size="small" {icon} onclick={onconfirm}>{question}</Button>
{:else}
  <Button kind="bare" size="small" {icon} {label} onclick={() => (asking = true)} />
{/if}
