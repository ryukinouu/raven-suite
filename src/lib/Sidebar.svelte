<script lang="ts">
  // The window's left side: search, Home, each app with what it is doing, Pro, Settings, and the
  // hub's own version (with its update, when there is one).
  import type { Snapshot } from './types.ts'
  import { go, nav, openPalette } from './nav.svelte.ts'
  import { busy } from './ui.svelte.ts'
  import * as run from './run.ts'
  import { proLine } from './proStatus.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'

  let { snapshot }: { snapshot: Snapshot | null } = $props()

  const hasPro = $derived(snapshot?.apps.some((a) => a.pro.length > 0) ?? false)
</script>

<nav class="side" aria-label="Raven Suite">
  <button class="search" onclick={openPalette}>
    <Icon name="search" size={15} />
    <span>Search</span>
    <kbd>{snapshot?.platform === 'macos' ? 'Cmd K' : 'Ctrl K'}</kbd>
  </button>

  <button class="item" class:active={nav.page.name === 'home'} onclick={() => go({ name: 'home' })}>
    <span class="glyph"><Icon name="home" size={17} /></span>
    Home
  </button>

  <p class="label">Apps</p>
  {#each snapshot?.apps ?? [] as app (app.id)}
    {@const here = nav.page.name === 'app' && nav.page.id === app.id}
    <button
      class="item app accented"
      class:active={here}
      style:--app-accent={app.accent}
      onclick={() => go({ name: 'app', id: app.id })}
    >
      <AppIcon name={app.name} accent={app.accent} glyph={app.glyph} size={24} />
      <span class="name">{app.name}</span>
      {#if app.status !== 'available'}
        <span class="soon">Soon</span>
      {:else if app.notYetOn}
        <span class="soon" title="Not on {app.notYetOn} yet">Later</span>
      {:else if app.busy}
        <span class="mark" title="Installing"><Icon name="refresh" size={13} spin /></span>
      {:else if app.running}
        <span class="dot" title="Running"></span>
      {:else if app.updateAvailable}
        <span class="mark update" title="Update available"><Icon name="arrow-up" size={13} /></span>
      {/if}
    </button>
  {/each}

  <div class="spacer"></div>

  {#if hasPro}
    <button class="pro" class:active={nav.page.name === 'pro'} onclick={() => go({ name: 'pro' })}>
      <span class="pro-title"><Icon name="sparkle" size={15} />Raven Suite Pro</span>
      <span class="pro-line">
        {snapshot ? proLine(snapshot.pro) : 'Support the project and get extras.'}
      </span>
    </button>
  {/if}

  <button class="item" class:active={nav.page.name === 'help'} onclick={() => go({ name: 'help' })}>
    <span class="glyph"><Icon name="help" size={17} /></span>
    Get help
  </button>

  <button class="item" class:active={nav.page.name === 'settings'} onclick={() => go({ name: 'settings' })}>
    <span class="glyph"><Icon name="settings" size={17} /></span>
    Settings
  </button>

  {#if snapshot}
    <div class="version">
      <span>Version {snapshot.hubVersion}</span>
      {#if snapshot.hubUpdate}
        <button
          class="hub-update"
          disabled={busy.updatingHub}
          title={snapshot.hubUpdate.notes ?? undefined}
          onclick={() => run.updateHub(snapshot.hubUpdate!.version)}
        >
          <Icon name="arrow-up" size={12} />
          {busy.updatingHub ? 'Updating…' : `Update to ${snapshot.hubUpdate.version}`}
        </button>
      {/if}
    </div>
  {/if}
</nav>

<style>
  .side {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    padding: 10px 10px 12px;
    overflow-y: auto;
  }

  button {
    font: inherit;
    cursor: pointer;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 36px;
    margin-bottom: 10px;
    padding: 0 8px 0 11px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: rgb(var(--tint) / 0.03);
    color: var(--text-3);
    transition:
      background 0.15s,
      border-color 0.15s;
  }
  .search:hover {
    background: rgb(var(--tint) / 0.06);
    border-color: rgb(var(--tint) / 0.2);
  }
  .search span {
    flex: 1;
    text-align: left;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px 0 8px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--text-2);
    font-weight: 550;
    text-align: left;
    transition:
      background 0.12s,
      color 0.12s;
  }
  .item:hover {
    background: rgb(var(--tint) / 0.05);
    color: var(--text);
  }
  .item.active {
    background: rgb(var(--tint) / 0.08);
    color: var(--text);
  }
  .glyph {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .label {
    margin: 16px 0 4px 10px;
    color: var(--text-3);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  .dot {
    width: 8px;
    height: 8px;
    margin-right: 3px;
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
  .mark {
    display: grid;
    place-items: center;
    color: var(--text-3);
  }
  .mark.update {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: color-mix(in oklab, var(--accent), transparent 80%);
    color: var(--accent-text);
  }
  .soon {
    padding: 1px 7px;
    border: 1px dashed var(--line-2);
    border-radius: 999px;
    color: var(--text-3);
    font-size: 10.5px;
    font-weight: 600;
  }

  .spacer {
    flex: 1;
    min-height: 16px;
  }

  /* The Pro card: ink with the sheen as its border. */
  .pro {
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin-bottom: 6px;
    padding: 11px 12px 12px;
    border: 1px solid transparent;
    border-radius: 12px;
    background:
      linear-gradient(var(--ink-2), var(--ink-2)) padding-box,
      linear-gradient(115deg, color-mix(in srgb, var(--sheen-1) 55%, transparent), color-mix(in srgb, var(--sheen-2) 25%, transparent) 50%, color-mix(in srgb, var(--sheen-3) 50%, transparent)) border-box;
    color: var(--text);
    text-align: left;
    transition: filter 0.15s;
  }
  .pro:hover,
  .pro.active {
    filter: var(--lift, brightness(1.25));
  }
  .pro-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 650;
  }
  .pro-title :global(svg) {
    color: var(--violet-light);
  }
  .pro-line {
    color: var(--text-3);
    font-size: 12px;
    line-height: 1.4;
  }

  .version {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
    margin: 8px 2px 0 10px;
    color: var(--text-3);
    font-size: 12px;
  }
  .hub-update {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 22px;
    padding: 0 9px;
    border: 0;
    border-radius: 999px;
    background: var(--sheen);
    color: var(--on-fill);
    font-size: 11.5px;
    font-weight: 650;
  }
  .hub-update:disabled {
    cursor: default;
    opacity: 0.7;
  }
</style>
