<script lang="ts">
  // An app's tile: its initial on its accent colour. Works for any app the catalog adds.
  let { name, accent = null, size = 48 }: { name: string; accent?: string | null; size?: number } = $props()
  const letter = $derived(name.trim().charAt(0).toUpperCase())
</script>

<div
  class="tile"
  style:--accent={accent ?? 'var(--raven)'}
  style:width="{size}px"
  style:height="{size}px"
  style:font-size="{Math.round(size * 0.44)}px"
  style:border-radius="{Math.round(size * 0.28)}px"
  aria-hidden="true"
>
  {letter}
</div>

<style>
  .tile {
    display: grid;
    place-items: center;
    flex: none;
    font-family: var(--font-display);
    font-weight: 650;
    color: #0b0c10;
    background: linear-gradient(
      140deg,
      color-mix(in oklab, var(--accent), white 22%),
      color-mix(in oklab, var(--accent), black 28%)
    );
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 0.28),
      0 8px 20px -10px var(--accent);
  }
</style>
