<script lang="ts">
  import "../../styles/ui/skeleton.css";

  interface Props {
    width?: string;
    height: string;
    radius?: string;
    /** place in a group, so its pulse trails the ones before it */
    order?: number;
  }

  let { width = "100%", height, radius = "8px", order = 0 }: Props = $props();
</script>

<span
  class="skeleton"
  aria-hidden="true"
  style:width
  style:height
  style:border-radius={radius}
  style:--order={order}
></span>
