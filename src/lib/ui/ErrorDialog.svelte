<script lang="ts">
  import AlertDialog from "./AlertDialog.svelte";
  import Button from "./Button.svelte";

  interface Props {
    title: string;
    message: string;
    /** the raw error, folded away for bug reports */
    details?: string;
    /** a way forward, like picking another source */
    action?: { label: string; icon: string; run: () => void };
    onclose: () => void;
  }

  let { title, message, details = "", action, onclose }: Props = $props();

  const COPIED_MS = 1500;

  let copied = $state(false);

  async function copyDetails() {
    try {
      await navigator.clipboard.writeText(`${title}\n${message}\n\n${details}`);
      copied = true;
      setTimeout(() => (copied = false), COPIED_MS);
    } catch (error) {
      console.error("failed to copy the error details:", error);
    }
  }
</script>

{#snippet rawError()}
  <details>
    <summary><i class="ri-arrow-right-s-line" aria-hidden="true"></i>Technical details</summary>
    <div class="alert-dialog-raw">
      <pre>{details}</pre>
      <Button size="small" icon={copied ? "ri-check-line" : "ri-file-copy-line"} onclick={copyDetails}>
        {copied ? "Copied" : "Copy"}
      </Button>
    </div>
  </details>
{/snippet}

<AlertDialog {title} {message} {onclose} details={details ? rawError : undefined}>
  <Button onclick={onclose}>Dismiss</Button>
  {#if action}
    <Button
      kind="main"
      icon={action.icon}
      onclick={() => {
        onclose();
        action.run();
      }}
    >
      {action.label}
    </Button>
  {/if}
</AlertDialog>
