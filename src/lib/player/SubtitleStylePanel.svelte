<script lang="ts">
  import { openExternalUrl } from "../api/backend";
  import Button from "../ui/Button.svelte";
  import ColorSwatch from "../ui/ColorSwatch.svelte";
  import SegmentedControl from "../ui/SegmentedControl.svelte";
  import Stepper from "../ui/Stepper.svelte";
  import Switch from "../ui/Switch.svelte";
  import { randomSubtitlePreview } from "../utils/subtitlePreviews";
  import type { Player } from "./player.svelte";
  import PlayerPanel from "./PlayerPanel.svelte";
  import { formatOffset } from "./playerShortcuts";
  import { subtitleStyle, type SubtitleStyle } from "./subtitleStyle.svelte";
  import "../../styles/player/subtitle-style-panel.css";

  let { player }: { player: Player } = $props();

  const { tracks } = $derived(player);
  const preview = randomSubtitlePreview();
  const style = $derived(subtitleStyle.current);
  const previewFont = $derived(style.font === "Geist" ? "'Geist Sans', sans-serif" : "sans-serif");
  const previewBackground = $derived(
    `color-mix(in srgb, ${style.backgroundColor} ${style.backgroundOpacity * 100}%, transparent)`,
  );

  type NumberSetting = { [Key in keyof SubtitleStyle]: SubtitleStyle[Key] extends number ? Key : never }[keyof SubtitleStyle];

  function step(setting: NumberSetting, amount: number, min: number, max: number) {
    const value = Math.min(max, Math.max(min, style[setting] + amount));
    // opacity moves in tenths, which don't add up exactly
    subtitleStyle.change({ [setting]: Math.round(value * 100) / 100 });
  }
</script>

{#snippet reset()}
  <Button kind="bare" size="small" onclick={() => subtitleStyle.reset()}>Reset</Button>
{/snippet}

<PlayerPanel {player} label="Subtitle style" width="480px" nested actions={reset}>
  <div class="subtitle-preview" style:background-image="url({preview.image})">
    <span
      style:font-family={previewFont}
      style:font-size="{style.fontSize * 0.8}px"
      style:font-weight={style.bold ? 700 : 500}
      style:color={style.color}
      style:background={previewBackground}
      style:-webkit-text-stroke="{style.outlineSize * 2}px {style.outlineColor}"
    >
      Subtitles will look like this
    </span>
  </div>
  <p class="subtitle-preview-credit">
    Photo by <button type="button" onclick={() => openExternalUrl(preview.photographerUrl)}>{preview.photographer}</button>
    on <button type="button" onclick={() => openExternalUrl(preview.photoUrl)}>Unsplash</button>
  </p>

  <div class="subtitle-settings">
    <div>
      <span>Font</span>
      <SegmentedControl
        label="Font"
        options={[{ id: "Geist", label: "Geist" }, { id: "default", label: "System" }]}
        bind:value={() => style.font, (font) => subtitleStyle.change({ font })}
      />
      <button
        type="button"
        class="subtitle-bold"
        aria-label="Bold"
        aria-pressed={style.bold}
        onclick={() => subtitleStyle.change({ bold: !style.bold })}
      >B</button>
    </div>
    <div>
      <span>Size</span>
      <Stepper label="Size" value="{style.fontSize}px" onstep={(way) => step("fontSize", way * 2, 12, 100)} />
      <ColorSwatch label="Text color" value={style.color} onchange={(color) => subtitleStyle.change({ color })} />
    </div>
    <div>
      <span>Outline</span>
      <Stepper label="Outline" value="{style.outlineSize}px" onstep={(way) => step("outlineSize", way, 0, 10)} />
      <ColorSwatch
        label="Outline color"
        value={style.outlineColor}
        onchange={(outlineColor) => subtitleStyle.change({ outlineColor })}
      />
    </div>
    <div>
      <span>Background</span>
      <Stepper
        label="Background"
        value="{Math.round(style.backgroundOpacity * 100)}%"
        onstep={(way) => step("backgroundOpacity", way * 0.1, 0, 1)}
      />
      <ColorSwatch
        label="Background color"
        value={style.backgroundColor}
        onchange={(backgroundColor) => subtitleStyle.change({ backgroundColor })}
      />
    </div>
    <div>
      <span>Position</span>
      <Stepper
        label="Position"
        value="{style.windowMargin}px"
        icons={["ri-arrow-down-line", "ri-arrow-up-line"]}
        onstep={(way) => step("windowMargin", way * 10, 0, 400)}
      />
    </div>
    <div>
      <span>Delay</span>
      <Stepper label="Delay" value={formatOffset(tracks.offset)} onstep={(way) => tracks.shiftOffset(way * 0.1)} />
    </div>
    <div>
      <span>Override styled subtitles</span>
      <Switch
        label="Override styled subtitles"
        checked={style.overrideAssStyles}
        onchange={(overrideAssStyles) => subtitleStyle.change({ overrideAssStyles })}
      />
    </div>
  </div>
</PlayerPanel>
