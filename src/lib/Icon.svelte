<script lang="ts" module>
  // 24×24 line icons, drawn for this app. The last three are the apps' own glyphs (the
  // catalog's `glyph`), which the website draws too.
  export const PATHS: Record<string, string[]> = {
    search: ['M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14', 'M20 20l-4-4'],
    refresh: ['M20 12a8 8 0 1 1-2.34-5.66', 'M20 4v5h-5'],
    play: ['M7.5 5.5v13l11-6.5z'],
    download: ['M12 4v11', 'M7 10l5 5 5-5', 'M5 20h14'],
    'arrow-up': ['M12 19V5', 'M6 11l6-6 6 6'],
    'arrow-left': ['M19 12H5', 'M11 6l-6 6 6 6'],
    'chevron-right': ['M9 6l6 6-6 6'],
    window: ['M4 5.5h16v13H4z', 'M4 9.5h16'],
    folder: [
      'M3 7.5A1.5 1.5 0 0 1 4.5 6H9l2 2h8.5A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z',
    ],
    file: ['M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7z', 'M14 3v4h4'],
    external: ['M14 4h6v6', 'M20 4l-9 9', 'M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5'],
    trash: ['M4 7h16', 'M10 7V4h4v3', 'M6 7l1 13h10l1-13'],
    x: ['M6 6l12 12', 'M18 6L6 18'],
    power: ['M12 3v8', 'M6.3 6.3a8 8 0 1 0 11.4 0'],
    settings: ['M4 7h9', 'M17 7h3', 'M15 5v4', 'M4 17h3', 'M11 17h9', 'M9 15v4'],
    home: ['M4 11l8-7 8 7', 'M6 9.5V20h12V9.5', 'M10 20v-5h4v5'],
    sparkle: [
      'M12 3l1.8 5.4a2.6 2.6 0 0 0 1.7 1.7L21 12l-5.5 1.9a2.6 2.6 0 0 0-1.7 1.7L12 21l-1.8-5.4a2.6 2.6 0 0 0-1.7-1.7L3 12l5.5-1.9a2.6 2.6 0 0 0 1.7-1.7z',
    ],
    check: ['M5 12.5l4.5 4.5L19 7.5'],
    info: ['M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18', 'M12 11v5', 'M12 7.6h.01'],
    globe: [
      'M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18',
      'M3 12h18',
      'M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3',
    ],
    keyboard: [
      'M3 7.5A1.5 1.5 0 0 1 4.5 6h15A1.5 1.5 0 0 1 21 7.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 16.5z',
      'M7 10h.01',
      'M11 10h.01',
      'M15 10h.01',
      'M8 14h8',
    ],
    tray: [
      'M4 6.5A1.5 1.5 0 0 1 5.5 5h13A1.5 1.5 0 0 1 20 6.5v11a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 17.5z',
      'M4 14h4l1.5 2.5h5L16 14h4',
    ],
    grid: ['M4 4h7v7H4z', 'M13 4h7v7h-7z', 'M4 13h7v7H4z', 'M13 13h7v7h-7z'],
    help: ['M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18', 'M9.4 9.3a2.7 2.7 0 0 1 5.2 1c0 1.8-2.6 2.3-2.6 4', 'M12 17.3h.01'],
    copy: ['M9 8.5h10.5V20H9z', 'M15 8.5V4.5H4.5V16H9'],
    eye: ['M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z', 'M12 9.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5'],
    send: ['M20.5 3.5L10 14', 'M20.5 3.5l-6.5 17-4-6.5-6.5-4z'],
    cable: ['M9 3v5', 'M15 3v5', 'M6 8h12v4a6 6 0 0 1-12 0z', 'M12 18v3'],
    palette: [
      'M12 3a9 9 0 1 0 0 18c1 0 1.8-.8 1.8-1.8c0-.5-.2-.9-.5-1.2a1.8 1.8 0 0 1 1.3-3H17a4 4 0 0 0 4-4c0-4.4-4-8-9-8z',
      'M7.5 12h.01',
      'M9.8 7.8h.01',
      'M14.6 7.4h.01',
    ],
    type: ['M5 7V5h14v2', 'M12 5v14', 'M9 19h6'],
    chat: ['M5 5h14a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-6.5L8 19.5V16H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z'],
    // App glyphs.
    cast: [
      'M3 8V6.5A1.5 1.5 0 0 1 4.5 5h15A1.5 1.5 0 0 1 21 6.5v11a1.5 1.5 0 0 1-1.5 1.5H13',
      'M3 12a7 7 0 0 1 7 7',
      'M3 15.5A3.5 3.5 0 0 1 6.5 19',
      'M3 19h.01',
    ],
    book: [
      'M12 6.5C10.2 5.2 7.7 4.7 4 5v13c3.7-.3 6.2.2 8 1.5',
      'M12 6.5c1.8-1.3 4.3-1.8 8-1.5v13c-3.7-.3-6.2.2-8 1.5',
      'M12 6.5v13',
    ],
    players: [
      'M6 9.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5',
      'M18 3.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5',
      'M18 15.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5',
      'M8.2 10.9l7.6-3.8',
      'M8.2 13.1l7.6 3.8',
    ],
    stick: [
      'M9.9 12a2.1 2.1 0 1 0 4.2 0a2.1 2.1 0 1 0-4.2 0',
      'M11 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0',
      'M12 12h.01',
      'M9.7 5L12 2.7L14.3 5',
      'M9.7 19L12 21.3L14.3 19',
      'M5 9.7L2.7 12L5 14.3',
      'M19 9.7L21.3 12L19 14.3',
    ],
    'stick-large': [
      'M9.4 12a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0-5.2 0',
      'M10.9 12a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0',
      'M9.7 5L12 2.7L14.3 5',
      'M9.7 19L12 21.3L14.3 19',
      'M5 9.7L2.7 12L5 14.3',
      'M19 9.7L21.3 12L19 14.3',
    ],
    gamepad: [
      'M7.8 5.2h8.4c2.7 0 4.6 1.8 5 4.4l1 5.8c.6 3.5-3.3 4.9-5 2.3l-.7-1c-.4-.7-1-1-1.8-1H9.3c-.8 0-1.4.3-1.8 1l-.7 1c-1.7 2.6-5.6 1.2-5-2.3l1-5.8c.4-2.6 2.3-4.4 5-4.4z',
      'M7.6 8.1v4.8',
      'M5.2 10.5h4.8',
      'M16.3 8.2h.01',
      'M18.6 10.5h.01',
      'M16.3 12.8h.01',
      'M14 10.5h.01',
    ],
    'gamepad-large': [
      'M7.8 5.2h8.4c2.7 0 4.6 1.8 5 4.4l1 5.8c.6 3.5-3.3 4.9-5 2.3l-.7-1c-.4-.7-1-1-1.8-1H9.3c-.8 0-1.4.3-1.8 1l-.7 1c-1.7 2.6-5.6 1.2-5-2.3l1-5.8c.4-2.6 2.3-4.4 5-4.4z',
    ],
  }

  // What is inside a large drawing's outline: drawn in a finer line (0.6 of it).
  export const FINE: Record<string, string[]> = {
    'gamepad-large': [
      'M6.7 8.2h1.4v1.5h1.5v1.4h-1.5v1.5h-1.4v-1.5h-1.5v-1.4h1.5z',
      'M16.6 7.74l.78 1.32h-1.56z',
      'M17.9 10.4a.7 .7 0 1 0 1.4 0a.7 .7 0 1 0-1.4 0',
      'M15.97 11.77l1.26 1.26',
      'M17.23 11.77l-1.26 1.26',
      'M13.97 9.77h1.26v1.26h-1.26z',
    ],
  }
</script>

<script lang="ts">
  let {
    name,
    size = 16,
    spin = false,
    stroke = 2,
  }: { name: string; size?: number; spin?: boolean; stroke?: number } = $props()
</script>

<svg
  class:spin
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each PATHS[name] ?? [] as d (d)}
    <path {d} />
  {/each}
  {#each FINE[name] ?? [] as d (d)}
    <path {d} stroke-width={stroke * 0.6} />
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
