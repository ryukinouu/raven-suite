<script lang="ts">
  import type { AppView, Progress } from './types.ts'
  import { formatSize, metaLine, primaryFor, statusFor } from './format.ts'
  import * as run from './run.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'

  let { app, progress }: { app: AppView; progress?: Progress } = $props()

  let menuOpen = $state(false)
  let menuPlace = $state('')
  let menuWrap: HTMLDivElement | undefined = $state()

  /** Places the menu against the window (so the scrolling list cannot cut it off): below the
   *  button if it fits there or there is more room below, else above; never past the edge. */
  function toggleMenu(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
    const below = window.innerHeight - rect.bottom - 16
    const above = rect.top - 16
    const right = `right:${Math.round(window.innerWidth - rect.right)}px`
    menuPlace =
      below >= 330 || below >= above
        ? `top:${Math.round(rect.bottom + 8)}px;${right};max-height:${Math.round(below)}px`
        : `bottom:${Math.round(window.innerHeight - rect.top + 8)}px;${right};max-height:${Math.round(above)}px`
    menuOpen = !menuOpen
  }

  const primary = $derived(primaryFor(app))
  const status = $derived(statusFor(app))
  const available = $derived(app.status === 'available')
  const installed = $derived(app.installState === 'installed')
  const pct = $derived(
    progress && progress.total > 0 ? Math.min(100, Math.round((progress.received / progress.total) * 100)) : 0,
  )
  const primaryIcon = $derived(
    { install: 'download', reinstall: 'download', launch: 'play', show: 'window', none: '' }[primary.kind],
  )

  function outside(e: MouseEvent) {
    if (menuOpen && menuWrap && !menuWrap.contains(e.target as Node)) menuOpen = false
  }
  function pick(fn: () => unknown) {
    menuOpen = false
    fn()
  }
</script>

<svelte:window
  onclick={outside}
  onkeydown={(e) => e.key === 'Escape' && (menuOpen = false)}
  onwheel={() => (menuOpen = false)}
  onresize={() => (menuOpen = false)}
/>

<article class="card" class:soon={!available} class:running={app.running} style:--accent={app.accent ?? 'var(--raven)'}>
  <div class="glow" aria-hidden="true"></div>

  <header>
    <AppIcon name={app.name} accent={app.accent} size={46} />
    <div class="titles">
      <h2>{app.name}</h2>
      <p class="product">{app.product}</p>
    </div>
    <span class="status {status.tone}">
      {#if status.tone === 'running'}<span class="dot"></span>{/if}
      {status.label}
    </span>
  </header>

  <p class="tagline">{app.tagline}</p>

  {#if app.pro.length}
    <ul class="pro">
      {#each app.pro as feature (feature.id)}
        <li title={feature.description}><span class="badge">PRO</span>{feature.label}</li>
      {/each}
    </ul>
  {/if}

  <footer>
    {#if app.busy}
      <div class="progress" role="progressbar" aria-label="Downloading {app.name}" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
        <div class="track"><div class="bar" style:width="{pct}%"></div></div>
        <span>{progress ? `${formatSize(progress.received)} of ${formatSize(progress.total)}` : 'Starting download…'}</span>
      </div>
    {:else}
      <p class="meta" title={app.installed?.path ?? app.releaseError ?? ''}>{metaLine(app)}</p>
    {/if}

    <div class="buttons">
      {#if app.running}
        <button class="ghost" onclick={() => run.close(app)}><Icon name="power" size={14} />Close</button>
      {:else if installed && app.updateAvailable && !app.busy}
        <button class="ghost" onclick={() => run.install(app)}><Icon name="arrow-up" size={14} />Update</button>
      {/if}

      <button class="primary" disabled={primary.disabled} title={primary.hint ?? ''} onclick={() => run.primary(app)}>
        {#if primaryIcon}<Icon name={primaryIcon} size={14} />{/if}
        {primary.label}
      </button>

      {#if available}
        <div class="menu-wrap" bind:this={menuWrap}>
          <button
            class="icon-button"
            aria-label="More for {app.name}"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            onclick={toggleMenu}
          >
            <Icon name="more" />
          </button>
          {#if menuOpen}
            <div class="menu" style={menuPlace} role="menu">
              {#each app.actions as action (action.id)}
                {@const blocked = action.kind === 'start' && (!installed || (action.needsNotRunning && app.running))}
                <button
                  role="menuitem"
                  disabled={blocked}
                  title={blocked ? (installed ? `Close ${app.name} first` : `Install ${app.name} first`) : ''}
                  onclick={() => pick(() => run.launch(app, action.id))}
                >
                  <Icon name={action.kind === 'open' ? 'folder' : 'play'} size={14} />{action.label}
                </button>
              {/each}
              {#if app.actions.length}<hr />{/if}
              <button role="menuitem" disabled={app.busy || app.running} onclick={() => pick(() => run.locate(app))}>
                <Icon name="file" size={14} />Use a copy I already have…
              </button>
              {#if app.installed}
                <button role="menuitem" onclick={() => pick(() => run.reveal(app))}>
                  <Icon name="folder" size={14} />Show program in its folder
                </button>
              {/if}
              <button role="menuitem" onclick={() => pick(() => run.releases(app))}>
                <Icon name="external" size={14} />Release notes
              </button>
              {#if app.installed}
                <hr />
                <button
                  role="menuitem"
                  class="danger"
                  disabled={app.running || app.busy}
                  onclick={() => pick(() => run.remove(app))}
                >
                  <Icon name="trash" size={14} />Remove from Raven Suite
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </footer>
</article>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px;
    border: 1px solid var(--line);
    border-radius: 18px;
    background: linear-gradient(180deg, rgb(255 255 255 / 0.03), rgb(255 255 255 / 0.01)), var(--card);
    transition:
      border-color 0.2s,
      transform 0.2s;
    min-height: 220px;
  }
  .card:hover {
    border-color: var(--line-2);
  }
  .card.running {
    border-color: color-mix(in oklab, var(--accent), transparent 55%);
  }
  .glow {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
    overflow: hidden;
    background: radial-gradient(120% 80% at 100% 0%, color-mix(in oklab, var(--accent), transparent 86%), transparent 60%);
  }
  .card.soon .glow {
    opacity: 0.5;
  }

  header {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 20px;
    font-weight: 620;
    letter-spacing: -0.01em;
  }
  .product {
    margin: 2px 0 0;
    font-size: 12.5px;
    color: var(--text-3);
  }

  .status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: 999px;
    font-size: 11.5px;
    font-weight: 600;
    white-space: nowrap;
    border: 1px solid var(--line-2);
    color: var(--text-3);
  }
  .status.installed {
    color: var(--text-2);
  }
  .status.running {
    color: var(--ok);
    border-color: color-mix(in oklab, var(--ok), transparent 65%);
    background: color-mix(in oklab, var(--ok), transparent 90%);
  }
  .status.update {
    color: var(--accent);
    border-color: color-mix(in oklab, var(--accent), transparent 60%);
  }
  .status.soon {
    color: var(--raven-light);
    border-style: dashed;
  }
  .status.warn {
    color: var(--warn);
    border-color: color-mix(in oklab, var(--warn), transparent 60%);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 0 0 var(--ok);
    animation: pulse 2s infinite;
  }
  @keyframes pulse {
    0% {
      box-shadow: 0 0 0 0 color-mix(in oklab, var(--ok), transparent 40%);
    }
    70% {
      box-shadow: 0 0 0 6px transparent;
    }
  }

  .tagline {
    position: relative;
    margin: 0;
    color: var(--text-2);
    line-height: 1.5;
    flex: 1;
  }

  .pro {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .pro li {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    cursor: help;
  }
  .badge {
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: #0b0c10;
    background: linear-gradient(120deg, var(--raven-light), var(--teal));
  }

  footer {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 12px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
  /* The version line keeps at least 150px; with less, it takes its own row above the buttons. */
  .meta,
  .progress {
    flex: 1 1 150px;
    min-width: 0;
  }
  .buttons {
    margin-left: auto;
  }
  .meta {
    margin: 0;
    font-size: 12.5px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .progress {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
    color: var(--text-3);
  }
  .track {
    height: 5px;
    border-radius: 999px;
    background: var(--line);
    overflow: hidden;
  }
  .bar {
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.15s;
  }

  .buttons {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .primary {
    background: var(--accent);
    color: #0b0c10;
  }
  .primary:not(:disabled):hover {
    filter: brightness(1.1);
  }

  .menu-wrap {
    position: relative;
  }
  .menu {
    position: fixed;
    z-index: 20;
    overflow-y: auto;
    min-width: 260px;
    padding: 6px;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: var(--menu);
    box-shadow: 0 18px 40px -12px rgb(0 0 0 / 0.7);
  }
  .menu button {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 10px;
    width: 100%;
    height: auto;
    padding: 8px 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--text);
    font-weight: 450;
    text-align: left;
  }
  .menu button:not(:disabled):hover {
    background: var(--line);
  }
  .menu button:disabled {
    color: var(--text-3);
  }
  .menu .danger:not(:disabled) {
    color: var(--danger);
  }
  .menu hr {
    margin: 5px 4px;
    border: 0;
    border-top: 1px solid var(--line);
  }
</style>
