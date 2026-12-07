<script lang="ts" module>
  // 24×24 line icons, drawn for this app.
  const PATHS: Record<string, string[]> = {
    search: ['M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14', 'M20 20l-4-4'],
    refresh: ['M20 12a8 8 0 1 1-2.34-5.66', 'M20 4v5h-5'],
    play: ['M7.5 5.5v13l11-6.5z'],
    download: ['M12 4v11', 'M7 10l5 5 5-5', 'M5 20h14'],
    'arrow-up': ['M12 19V5', 'M6 11l6-6 6 6'],
    window: ['M4 5.5h16v13H4z', 'M4 9.5h16'],
    folder: [
      'M3 7.5A1.5 1.5 0 0 1 4.5 6H9l2 2h8.5A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z',
    ],
    file: ['M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7z', 'M14 3v4h4'],
    external: ['M14 4h6v6', 'M20 4l-9 9', 'M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5'],
    trash: ['M4 7h16', 'M10 7V4h4v3', 'M6 7l1 13h10l1-13'],
    more: ['M5 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2', 'M12 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2', 'M19 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2'],
    x: ['M6 6l12 12', 'M18 6L6 18'],
    power: ['M12 3v8', 'M6.3 6.3a8 8 0 1 0 11.4 0'],
    settings: ['M4 7h9', 'M17 7h3', 'M15 5v4', 'M4 17h3', 'M11 17h9', 'M9 15v4'],
  }
</script>

<script lang="ts">
  let { name, size = 16, spin = false }: { name: string; size?: number; spin?: boolean } = $props()
</script>

<svg
  class:spin
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each PATHS[name] ?? [] as d (d)}
    <path {d} />
  {/each}
</svg>

<style>
  svg {
    flex: none;
  }
  .spin {
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
