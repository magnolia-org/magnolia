<script lang="ts">
  import Button from "./Button.svelte";
  import "../../styles/ui/problem.css";

  let { text, ondismiss }: { text: string; ondismiss: () => void } = $props();
</script>

<div class="ui-problem" role="alert">
  <i class="ri-error-warning-line" aria-hidden="true"></i>
  <span>{text}</span>
  <Button kind="bare" size="small" icon="ri-close-line" label="Dismiss" onclick={ondismiss} />
</div>
