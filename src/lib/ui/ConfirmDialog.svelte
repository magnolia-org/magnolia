<script lang="ts">
  import AlertDialog from "./AlertDialog.svelte";
  import Button from "./Button.svelte";

  interface Props {
    title: string;
    message: string;
    confirmLabel: string;
    icon?: string;
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { title, message, confirmLabel, icon = "ri-delete-bin-line", onconfirm, oncancel }: Props = $props();
</script>

<AlertDialog {title} {message} onclose={oncancel}>
  <Button onclick={oncancel}>Cancel</Button>
  <Button kind="danger" {icon} onclick={onconfirm}>{confirmLabel}</Button>
</AlertDialog>
