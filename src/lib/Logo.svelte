<script lang="ts">
  // The Raven Suite mark; the same drawing as src-tauri/icons/app-icon.svg. A theme without
  // colour takes the colour out of it by its class (themes.css).
  let { size = 28 }: { size?: number } = $props()
</script>

<svg class="logo" width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
  <defs>
    <linearGradient id="raven-tile" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#8b7cf6" />
      <stop offset="1" stop-color="#2bb8c9" />
    </linearGradient>
  </defs>
  <rect x="3" y="3" width="94" height="94" rx="22" fill="url(#raven-tile)" />
  <g transform="translate(50 50) scale(0.82) translate(-56 -55)">
    <polygon fill="#0d0c14" points="20,78 26,50 38,33 52,24 66,25 76,33 94,41 75,46 68,53 63,68 52,80 34,85" />
    <polygon fill="#fff" fill-opacity="0.1" points="38,33 52,24 66,25 54,38" />
    <circle cx="64" cy="34" r="3.2" fill="#e9e7ff" />
  </g>
</svg>
