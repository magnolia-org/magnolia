<script lang="ts">
  import "../../styles/ui/stepper.css";

  interface Props {
    label: string;
    /** the current value as text */
    value: string;
    icons?: [lower: string, raise: string];
    onstep: (direction: -1 | 1) => void;
  }

  let { label, value, icons = ["ri-subtract-line", "ri-add-line"], onstep }: Props = $props();
</script>

<div class="stepper" role="group" aria-label={label}>
  <button type="button" aria-label="Lower {label.toLowerCase()}" onclick={() => onstep(-1)}>
    <i class={icons[0]} aria-hidden="true"></i>
  </button>
  <output>{value}</output>
  <button type="button" aria-label="Raise {label.toLowerCase()}" onclick={() => onstep(1)}>
    <i class={icons[1]} aria-hidden="true"></i>
  </button>
</div>
