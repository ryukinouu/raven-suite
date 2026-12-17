<script lang="ts">
  // One app's page: start it, run its actions, see its version and what supporters get with Pro, manage it.
  import type { AppView, Platform, Progress, ProView } from './types.ts'
  import { editionLabel, formatDate, formatSize, offered, primaryFor, proVersionWaits, versionLabel } from './format.ts'
  import { copyToLocate } from './platform.ts'
  import { supporter, unlocked } from './proStatus.ts'
  import { go } from './nav.svelte.ts'
  import * as run from './run.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'
  import StatusPill from './StatusPill.svelte'

  let {
    app,
    pro,
    platform = 'windows',
    progress,
  }: { app: AppView; pro: ProView; platform?: Platform; progress?: Progress } = $props()

  const primary = $derived(primaryFor(app))
  const available = $derived(offered(app))
  const installed = $derived(app.installState === 'installed')
  const pct = $derived(
    progress && progress.total > 0 ? Math.min(100, Math.round((progress.received / progress.total) * 100)) : 0,
  )
  const primaryIcon = $derived(
    { install: 'download', reinstall: 'download', launch: 'play', show: 'window', none: '' }[primary.kind],
  )
  const latestLabel = $derived(
    app.latest ? editionLabel(versionLabel(app.latest.version, app.latest.publishedAt), app.latest.pro) : null,
  )
  const installedLabel = $derived(
    app.installed ? editionLabel(versionLabel(app.installed.version, app.installed.publishedAt), app.installed.pro) : null,
  )
  // Pro is on and the app's Pro version waits to take the place of the build that is installed.
  const proWaits = $derived(proVersionWaits(app))
  const latestLine = $derived.by(() => {
    if (!app.latest) return app.releaseError ?? 'Checking GitHub…'
    const parts = [latestLabel]
    // A dated build ("Build of Dec 7, 2026") already says when.
    if (app.latest.publishedAt && !latestLabel?.startsWith('Build of')) parts.push(formatDate(app.latest.publishedAt))
    if (app.latest.size) parts.push(formatSize(app.latest.size))
    if (app.releaseStale) parts.push('offline')
    return parts.join(' · ')
  })
</script>

<div class="page accented" style:--app-accent={app.accent}>
  <div class="aura" aria-hidden="true"></div>

  <button class="btn btn-quiet btn-s back" onclick={() => go({ name: 'home' })}>
    <Icon name="arrow-left" size={14} />Home
  </button>

  <header class="hero">
    <AppIcon name={app.name} accent={app.accent} glyph={app.glyph} size={76} />
    <div class="titles">
      <div class="name">
        <h1>{app.name}</h1>
        <StatusPill {app} />
      </div>
      <p class="product">{app.product}{installedLabel ? ` · ${installedLabel}` : ''}</p>
      <p class="tagline">{app.tagline}</p>
    </div>
    {#if available}
      <div class="actions">
        {#if app.running}
          <button class="btn btn-ghost btn-l" onclick={() => run.close(app)}><Icon name="power" size={16} />Close</button>
        {/if}
        <button class="btn btn-primary btn-l" disabled={primary.disabled} title={primary.hint ?? ''} onclick={() => run.primary(app)}>
          {#if primaryIcon}<Icon name={primaryIcon} size={16} />{/if}
          {primary.label}
        </button>
      </div>
    {/if}
  </header>

  {#if app.notYetOn}
    <div class="notice">
      <Icon name="info" size={18} />
      <p>
        {app.name} is not available on {app.notYetOn} yet. It is coming later, and will show up here, ready to
        install, as soon as it is.
      </p>
    </div>
  {:else if !available}
    <div class="notice">
      <Icon name="info" size={18} />
      <p>{app.name} is in development. It will show up here, ready to install, as soon as it is released.</p>
    </div>
  {:else if app.busy}
    <div class="notice">
      <div class="progress" role="progressbar" aria-label="Downloading {app.name}" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
        <p>
          <strong>Downloading {app.product}</strong>
          <span>{progress ? `${formatSize(progress.received)} of ${formatSize(progress.total)}` : 'Starting…'}</span>
        </p>
        <div class="track"><div class="bar" style:width="{pct}%"></div></div>
      </div>
    </div>
  {:else if app.needsHub}
    <div class="notice warn">
      <Icon name="info" size={18} />
      <p>{app.name} needs Raven Suite {app.needsHub} or newer. Update Raven Suite first.</p>
    </div>
  {:else if app.installState === 'missing'}
    <div class="notice warn">
      <Icon name="info" size={18} />
      <p>The program file is gone. <strong>Reinstall</strong> puts it back; {app.product}'s settings and files are kept.</p>
    </div>
  {:else if installed && app.updateAvailable}
    <div class="notice update">
      <Icon name="arrow-up" size={18} />
      <p>
        {#if proWaits}
          <strong>The Pro version is ready.</strong>
          {app.running ? `Close ${app.name} to get it.` : `It is ${app.product} with its Pro features in it.`}
        {:else}
          <strong>{latestLabel} is available.</strong>
          {app.running ? `Close ${app.name} to update it.` : `You have ${installedLabel}.`}
        {/if}
      </p>
      <button class="btn btn-quiet btn-s" onclick={() => run.releases(app)}>Release notes<Icon name="external" size={13} /></button>
      <button class="btn btn-primary btn-s" disabled={app.running} onclick={() => run.install(app)}>
        {proWaits ? 'Get the Pro version' : 'Update'}
      </button>
    </div>
  {:else if !app.latest && app.releaseError}
    <div class="notice warn">
      <Icon name="info" size={18} />
      <p>{app.releaseError}</p>
      <button class="btn btn-quiet btn-s" onclick={run.checkUpdates}>Try again</button>
    </div>
  {/if}

  {#if available && app.actions.length}
    <h2 class="section-title">Quick actions</h2>
    <div class="tiles">
      {#each app.actions as action (action.id)}
        {@const blocked = action.kind === 'start' && (!installed || (action.needsNotRunning && app.running))}
        <button
          class="tile"
          disabled={blocked}
          title={blocked ? (installed ? `Close ${app.name} first` : `Install ${app.name} first`) : ''}
          onclick={() => run.launch(app, action.id)}
        >
          <span class="tile-icon"><Icon name={action.kind === 'open' ? 'folder' : 'play'} size={15} /></span>
          <span class="tile-label">{action.label}</span>
          <Icon name="chevron-right" size={15} />
        </button>
      {/each}
    </div>
  {/if}

  {#if app.pro.length}
    <h2 class="section-title">For Supporters</h2>
    <div class="surface rows">
      {#each app.pro as feature (feature.id)}
        <div class="row">
          <span class="pro-badge">PRO</span>
          <div class="text">
            <strong>{feature.label}</strong>
            <span>{feature.description}</span>
          </div>
          {#if unlocked(pro, feature.id)}
            <span class="pill unlocked"><Icon name="check" size={12} stroke={2.6} />Unlocked</span>
          {/if}
        </div>
      {/each}
      <button class="row more" onclick={() => go({ name: 'pro' })}>
        <span class="text">
          <span>{pro.status === 'active' ? 'Pro is active on this PC' : supporter(pro) ? 'Pro on this PC needs a look' : 'Support Raven Suite and get Pro'}</span>
        </span>
        <Icon name="chevron-right" size={15} />
      </button>
    </div>
  {/if}

  {#if !available && app.usesLabels.length}
    <h2 class="section-title">Details</h2>
    <div class="surface rows">
      <div class="row">
        <div class="text">
          <strong>Uses {app.usesLabels.join(' and ')}</strong>
          <span>Only one app at a time can use it. Raven Suite asks before starting a second one.</span>
        </div>
      </div>
    </div>
  {/if}

  {#if available}
    <h2 class="section-title">Details</h2>
    <div class="surface rows">
      {#if app.installed}
        <div class="row">
          <div class="text">
            <strong>{installedLabel} · {app.installed.source === 'located' ? 'your copy' : 'installed by Raven Suite'}</strong>
            <span class="path selectable" title={app.installed.path}>{app.installed.path}</span>
          </div>
          <button class="btn btn-ghost btn-s" onclick={() => run.reveal(app)}><Icon name="folder" size={14} />Show in folder</button>
        </div>
      {/if}
      <div class="row">
        <div class="text">
          <strong>Latest release</strong>
          <span>{latestLine}</span>
        </div>
        <button class="btn btn-ghost btn-s" onclick={() => run.releases(app)}>Release notes<Icon name="external" size={13} /></button>
      </div>
      {#if app.usesLabels.length}
        <div class="row">
          <div class="text">
            <strong>Uses {app.usesLabels.join(' and ')}</strong>
            <span>Only one app at a time can use it. Raven Suite asks before starting a second one.</span>
          </div>
        </div>
      {/if}
      <div class="row">
        <div class="text">
          <strong>Use a copy I already have</strong>
          <span>Point Raven Suite at {copyToLocate(platform, app.product)} instead of downloading one.</span>
        </div>
        <button class="btn btn-ghost btn-s" disabled={app.busy || app.running} onclick={() => run.locate(app)}>
          <Icon name="file" size={14} />Choose file…
        </button>
      </div>
      {#if app.installed}
        <div class="row">
          <div class="text">
            <strong>Remove from Raven Suite</strong>
            <span>
              {app.installed.source === 'located'
                ? 'Raven Suite stops using your copy. The file stays where it is.'
                : `Deletes the downloaded program. ${app.product}'s settings and files are kept.`}
            </span>
          </div>
          <button class="btn btn-ghost btn-s btn-danger" disabled={app.running || app.busy} onclick={() => run.remove(app)}>
            <Icon name="trash" size={14} />Remove
          </button>
        </div>
      {/if}
    </div>
  {/if}

  <button class="help" onclick={() => go({ name: 'help', app: app.id })}>
    <Icon name="help" size={16} />
    <span>Something wrong with {app.name}, or a question? <strong>Get help</strong></span>
    <Icon name="chevron-right" size={15} />
  </button>
</div>

<style>
  .page {
    position: relative;
  }
  /* The app's colour, as light from the top of the page. */
  .aura {
    position: absolute;
    inset: 0 0 auto;
    height: 300px;
    pointer-events: none;
    background: radial-gradient(70% 100% at 18% 0%, color-mix(in oklab, var(--accent), transparent 82%), transparent 70%);
  }
  .back {
    position: relative;
    margin: -8px 0 14px -12px;
  }

  .hero {
    position: relative;
    display: flex;
    align-items: center;
    gap: 22px;
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h1 {
    font-size: 32px;
    letter-spacing: -0.025em;
  }
  .product {
    margin-top: 2px;
    color: var(--text-3);
  }
  .tagline {
    margin-top: 8px;
    max-width: 600px;
    color: var(--text-2);
    font-size: 15px;
  }
  .actions {
    display: flex;
    gap: 10px;
  }
  .actions .btn-primary {
    min-width: 132px;
  }
  /* In a narrow window the buttons take a row of their own. */
  @container (max-width: 660px) {
    .hero {
      flex-wrap: wrap;
    }
    .actions {
      width: 100%;
    }
    .actions .btn {
      flex: 1;
    }
  }

  .notice {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 24px;
    padding: 12px 14px 12px 16px;
    border: 1px solid var(--line-2);
    border-radius: var(--radius-m);
    background: var(--ink-2);
    color: var(--text-2);
  }
  .notice p {
    flex: 1;
  }
  .notice strong {
    color: var(--text);
    font-weight: 600;
  }
  .notice.update {
    border-color: color-mix(in oklab, var(--accent), transparent 60%);
    background: color-mix(in oklab, var(--accent), var(--ink-2) 90%);
  }
  .notice.update > :global(svg) {
    color: var(--accent-text);
  }
  .notice.warn {
    border-color: color-mix(in oklab, var(--warn), transparent 65%);
  }
  .notice.warn > :global(svg) {
    color: var(--warn);
  }
  .progress {
    flex: 1;
  }
  .progress p {
    display: flex;
    justify-content: space-between;
    margin-bottom: 9px;
  }
  .track {
    height: 6px;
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

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 10px;
  }
  .tile {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 8px 12px 8px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--ink-2);
    color: var(--text);
    font: inherit;
    font-weight: 550;
    text-align: left;
    cursor: pointer;
    transition:
      background 0.15s,
      border-color 0.15s;
  }
  .tile > :global(svg:last-child) {
    color: var(--text-3);
  }
  .tile:not(:disabled):hover {
    border-color: var(--line-2);
    background: var(--ink-3);
  }
  .tile:disabled {
    color: var(--text-3);
    cursor: default;
  }
  .tile-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: color-mix(in oklab, var(--accent), transparent 84%);
    color: var(--accent-text);
  }
  .tile:disabled .tile-icon {
    background: var(--ink-4);
    color: var(--text-3);
  }
  .tile-label {
    flex: 1;
  }

  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .text strong {
    font-weight: 600;
  }
  .text span {
    color: var(--text-3);
    font-size: 13px;
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row .pro-badge {
    align-self: flex-start;
    margin-top: 2px;
  }
  .unlocked {
    border-color: color-mix(in oklab, var(--ok), transparent 60%);
    background: color-mix(in oklab, var(--ok), transparent 90%);
    color: var(--ok);
  }
  .more {
    width: 100%;
    border: 0;
    border-top: 1px solid var(--line);
    background: none;
    color: var(--text-2);
    font: inherit;
    text-align: left;
    cursor: pointer;
    min-height: 44px;
  }
  .more .text span {
    color: var(--violet-light);
    font-weight: 600;
  }
  .more:hover {
    background: rgb(var(--tint) / 0.03);
  }

  .help {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    margin-top: 26px;
    padding: 12px 14px;
    border: 1px dashed var(--line-2);
    border-radius: var(--radius-m);
    background: none;
    color: var(--text-3);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;
  }
  .help span {
    flex: 1;
  }
  .help strong {
    color: var(--accent-text);
    font-weight: 600;
  }
  .help:hover {
    background: rgb(var(--tint) / 0.03);
    color: var(--text-2);
  }
</style>
