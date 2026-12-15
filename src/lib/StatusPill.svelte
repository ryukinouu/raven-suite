<script lang="ts">
  // What an app is doing, in a word: Running, Installed, Update available…
  import type { AppView } from './types.ts'
  import { statusFor } from './format.ts'

  let { app, solid = false }: { app: AppView; solid?: boolean } = $props()
  const status = $derived(statusFor(app))
</script>

<span class="pill status {status.tone} accented" class:solid style:--app-accent={app.accent}>
  {#if status.tone === 'running'}<span class="dot"></span>{/if}
  {status.label}
</span>

<style>
  .status {
    color: var(--text-3);
  }
  /* On top of a card's artwork. */
  .solid {
    border-color: rgb(var(--tint) / 0.1);
    background: color-mix(in srgb, var(--ink-0) 55%, transparent);
    backdrop-filter: blur(8px);
    color: var(--text-2);
  }
  .installed {
    color: var(--text-2);
  }
  .running {
    border-color: color-mix(in oklab, var(--ok), transparent 60%);
    background: color-mix(in oklab, var(--ok), transparent 88%);
    color: var(--ok);
  }
  .solid.running {
    background: color-mix(in oklab, var(--ok), var(--ink-0) 82%);
  }
  .update {
    border-color: color-mix(in oklab, var(--accent), transparent 55%);
    color: var(--accent-text);
  }
  .soon {
    border-style: dashed;
    color: var(--violet-light);
  }
  .warn {
    border-color: color-mix(in oklab, var(--warn), transparent 55%);
    color: var(--warn);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    animation: pulse 2s infinite;
  }
  @keyframes pulse {
    0% {
      box-shadow: 0 0 0 0 color-mix(in oklab, var(--ok), transparent 40%);
    }
    70% {
      box-shadow: 0 0 0 6px transparent;
    }
    100% {
      box-shadow: 0 0 0 0 transparent;
    }
  }
</style>
