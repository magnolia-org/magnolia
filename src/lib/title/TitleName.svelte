<script lang="ts">
  let { name }: { name: string } = $props();

  // [longest title, font size in px]
  const NAME_SIZES = [[12, 72], [32, 60], [64, 44], [Infinity, 34]] as const;

  const size = $derived(NAME_SIZES.find(([maxLength]) => name.length <= maxLength)![1]);
</script>

<h1 class="title-name" style:font-size="{size}px">{name}</h1>
