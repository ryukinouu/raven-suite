<script lang="ts">
  // An app on the Home page: its artwork, what it is, and its main button. Clicking anywhere
  // else on the card opens the app's page, where everything else is.
  import type { AppView, Progress } from './types.ts'
  import { formatSize, offered, primaryFor, shortMeta } from './format.ts'
  import { go } from './nav.svelte.ts'
  import * as run from './run.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon, { PATHS } from './Icon.svelte'
  import StatusPill from './StatusPill.svelte'

  let { app, progress }: { app: AppView; progress?: Progress } = $props()

  const primary = $derived(primaryFor(app))
  const available = $derived(offered(app))
  const installed = $derived(app.installState === 'installed')
  const pct = $derived(
    progress && progress.total > 0 ? Math.min(100, Math.round((progress.received / progress.total) * 100)) : 0,
  )
  const primaryIcon = $derived(
    { install: 'download', reinstall: 'download', launch: 'play', show: 'window', none: '' }[primary.kind],
  )
  // The glyph drawn large: its own drawing for that size if it has one (`gamepad-large`).
  const watermark = $derived(app.glyph && `${app.glyph}-large` in PATHS ? `${app.glyph}-large` : app.glyph && app.glyph in PATHS ? app.glyph : null)
</script>

<article class="card" class:soon={!available} class:running={app.running} style:--accent={app.accent ?? 'var(--violet)'}>
  <div class="art" aria-hidden="true">
    {#if watermark}
      <span class="watermark"><Icon name={watermark} size={150} stroke={1.1} /></span>
    {/if}
    <AppIcon name={app.name} accent={app.accent} glyph={app.glyph} size={54} />
  </div>
  <div class="status"><StatusPill {app} solid /></div>

  <div class="body">
    <h2><button class="open" onclick={() => go({ name: 'app', id: app.id })}>{app.name}</button></h2>
    <p class="product">{app.product}</p>
    <p class="tagline">{app.tagline}</p>
    {#if app.pro.length}
      <p class="pro">
        <span class="pro-badge">PRO</span>
        <span>{app.pro.map((f) => f.label).join(' · ')}</span>
      </p>
    {/if}
  </div>

  <footer>
    {#if app.busy}
      <div class="progress" role="progressbar" aria-label="Downloading {app.name}" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
        <div class="track"><div class="bar" style:width="{pct}%"></div></div>
        <span>{progress ? `${formatSize(progress.received)} of ${formatSize(progress.total)}` : 'Starting download…'}</span>
      </div>
    {:else}
      <p class="meta" title={app.releaseError ?? ''}>{shortMeta(app)}</p>
    {/if}

    <div class="buttons">
      {#if app.running}
        <button class="btn btn-ghost btn-icon" title="Close {app.name}" aria-label="Close {app.name}" onclick={() => run.close(app)}>
          <Icon name="power" size={15} />
        </button>
      {:else if installed && app.updateAvailable && !app.busy}
        <button class="btn btn-ghost" onclick={() => run.install(app)}><Icon name="arrow-up" size={14} />Update</button>
      {/if}
      {#if available}
        <button class="btn btn-primary main" disabled={primary.disabled} title={primary.hint ?? ''} onclick={() => run.primary(app)}>
          {#if primaryIcon}<Icon name={primaryIcon} size={14} />{/if}
          {primary.label}
        </button>
      {:else}
        <button class="btn btn-ghost main" onclick={() => go({ name: 'app', id: app.id })}>About {app.name}</button>
      {/if}
    </div>
  </footer>
</article>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--ink-2);
    transition:
      border-color 0.2s,
      transform 0.2s,
      box-shadow 0.2s;
  }
  .card:hover {
    border-color: var(--line-2);
    transform: translateY(-2px);
    box-shadow: 0 18px 40px -24px rgb(0 0 0 / 0.9);
  }
  .card.running {
    border-color: color-mix(in oklab, var(--accent), transparent 50%);
    box-shadow: 0 0 0 1px color-mix(in oklab, var(--accent), transparent 80%), 0 18px 50px -30px var(--accent);
  }

  /* The artwork: the app's colour as light falling across ink, with its glyph drawn large. */
  .art {
    position: relative;
    display: flex;
    align-items: flex-end;
    height: 112px;
    padding: 0 18px 16px;
    overflow: hidden;
    background:
      radial-gradient(130% 150% at 0% 0%, color-mix(in oklab, var(--accent), transparent 58%), transparent 62%),
      radial-gradient(80% 120% at 100% 100%, color-mix(in oklab, var(--accent), transparent 84%), transparent 70%),
      var(--ink-3);
    transition: filter 0.2s;
  }
  .card:hover .art {
    filter: brightness(1.12);
  }
  .card.soon .art {
    filter: saturate(0.55) brightness(0.9);
  }
  .watermark {
    position: absolute;
    right: -22px;
    top: -18px;
    color: var(--accent);
    opacity: 0.2;
    transform: rotate(-8deg);
  }
  .status {
    position: absolute;
    top: 12px;
    right: 12px;
  }

  .body {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: 14px 18px 16px;
  }
  h2 {
    font-size: 19px;
  }
  /* The name is the link to the app's page; its hit area is the whole card above the buttons. */
  .open {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
    cursor: pointer;
  }
  .open::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .open:focus-visible {
    outline: none;
  }
  .open:focus-visible::after {
    border-radius: var(--radius-l);
    outline: 2px solid var(--violet-light);
    outline-offset: -2px;
  }
  .product {
    margin-top: 1px;
    color: var(--text-3);
    font-size: 12.5px;
  }
  .tagline {
    flex: 1;
    margin-top: 10px;
    color: var(--text-2);
    line-height: 1.5;
  }
  .pro {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 12px;
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 18px;
  }
  .pro .pro-badge {
    flex: none;
  }

  footer {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px 14px;
    border-top: 1px solid var(--line);
  }
  .meta,
  .progress {
    min-height: 19px;
    padding: 0 4px;
  }
  .meta {
    overflow: hidden;
    color: var(--text-3);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-3);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .track {
    flex: 1;
    height: 5px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--ink-4);
  }
  .bar {
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.15s;
  }
  .buttons {
    display: flex;
    gap: 8px;
  }
  .main {
    flex: 1;
  }
</style>
