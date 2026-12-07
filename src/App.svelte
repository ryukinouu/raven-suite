<script lang="ts">
  import { onMount, tick } from 'svelte'
  import * as api from './lib/api.ts'
  import type { Progress, Snapshot } from './lib/types.ts'
  import { search, type Hit } from './lib/search.ts'
  import { hitVerb } from './lib/format.ts'
  import * as run from './lib/run.ts'
  import { errorText, toast } from './lib/ui.svelte.ts'
  import AppCard from './lib/AppCard.svelte'
  import QuickResults from './lib/QuickResults.svelte'
  import Toasts from './lib/Toasts.svelte'
  import ConfirmDialog from './lib/ConfirmDialog.svelte'
  import SettingsDialog from './lib/SettingsDialog.svelte'
  import Logo from './lib/Logo.svelte'
  import Icon from './lib/Icon.svelte'

  let snapshot = $state<Snapshot | null>(null)
  let progress = $state<Record<string, Progress>>({})
  let query = $state('')
  let selected = $state(0)
  let checking = $state(false)
  let settingsOpen = $state(false)
  let updatingHub = $state(false)
  let searchInput: HTMLInputElement | undefined = $state()

  const searching = $derived(query.trim().length > 0)
  const hits = $derived(snapshot ? search(snapshot.apps, query) : [])
  const installedCount = $derived(snapshot?.apps.filter((a) => a.installState === 'installed').length ?? 0)
  const runningCount = $derived(snapshot?.apps.filter((a) => a.running).length ?? 0)
  const catalogLabel = $derived(
    snapshot ? { bundled: 'built in', cached: 'saved copy', online: 'up to date' }[snapshot.catalog.source] : '',
  )

  onMount(() => {
    const unlisten = [
      api.onAppsChanged((s) => (snapshot = s)),
      api.onInstallProgress((p) => (progress[p.id] = p)),
      api.onUiRequest(takeRequests),
    ]
    api
      .getSnapshot()
      .then((s) => {
        snapshot = s
        return takeRequests()
      })
      .catch((e) => toast(errorText(e), 'error'))
    return () => unlisten.forEach((u) => u.then((stop) => stop()))
  })

  async function focusSearch() {
    settingsOpen = false
    await tick()
    searchInput?.focus()
    searchInput?.select()
  }

  // Requests from outside the window: the search keys, a Start-menu shortcut or the tray menu.
  // Taken only once the apps are known; the first snapshot takes any that came before.
  async function takeRequests() {
    if (!snapshot) return
    for (const request of await api.takeUiRequests()) {
      if (request.kind === 'focus-search') await focusSearch()
      else if (request.kind === 'notice') toast(request.text, 'error')
      else if (request.kind === 'confirm') {
        const app = snapshot.apps.find((a) => a.id === request.id)
        if (app) run.resolveConflict(app, request)
      }
    }
  }

  async function checkNow() {
    checking = true
    try {
      await api.checkUpdates()
    } catch (e) {
      toast(errorText(e), 'error')
    } finally {
      checking = false
    }
  }

  function runHit(hit: Hit) {
    if (hitVerb(hit).disabled) return
    if (hit.action) run.launch(hit.app, hit.action.id)
    else run.primary(hit.app)
  }

  function onWindowKey(e: KeyboardEvent) {
    const typing = document.activeElement instanceof HTMLInputElement
    if ((e.ctrlKey && e.key.toLowerCase() === 'k') || (e.key === '/' && !typing)) {
      e.preventDefault()
      searchInput?.focus()
      searchInput?.select()
    }
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      query = ''
      return
    }
    if (hits.length === 0) return
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      selected = (selected + 1) % hits.length
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      selected = (selected - 1 + hits.length) % hits.length
    } else if (e.key === 'Enter') {
      e.preventDefault()
      runHit(hits[selected])
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="shell">
  <header class="top">
    <div class="brand">
      <Logo size={30} />
      <span>Raven Suite</span>
    </div>
    <label class="search">
      <Icon name="search" size={15} />
      <input
        bind:this={searchInput}
        bind:value={query}
        oninput={() => (selected = 0)}
        onkeydown={onSearchKey}
        placeholder="Search apps and actions"
        spellcheck="false"
        autocomplete="off"
        aria-label="Search apps and actions"
      />
      <kbd>Ctrl K</kbd>
    </label>
    <button class="icon-button" title="Check for updates" aria-label="Check for updates" disabled={checking} onclick={checkNow}>
      <Icon name="refresh" spin={checking} />
    </button>
    <button class="icon-button" title="Settings" aria-label="Settings" onclick={() => (settingsOpen = true)}>
      <Icon name="settings" />
    </button>
  </header>

  <main>
    {#if !snapshot}
      <p class="loading">Loading…</p>
    {:else if searching}
      <QuickResults {hits} {selected} {query} onrun={runHit} onhover={(i) => (selected = i)} />
    {:else}
      <section class="intro">
        <h1>Your apps</h1>
        <p>
          {installedCount === 0 ? 'Nothing installed yet' : `${installedCount} installed`}{runningCount
            ? ` · ${runningCount} running`
            : ''}
        </p>
      </section>
      <div class="grid">
        {#each snapshot.apps as app (app.id)}
          <AppCard {app} progress={progress[app.id]} />
        {/each}
      </div>
    {/if}
  </main>

  <footer class="bar">
    {#if snapshot}
      <span class="version">
        Raven Suite {snapshot.hubVersion}
        {#if snapshot.hubUpdate}
          <button
            class="update"
            disabled={updatingHub}
            title={snapshot.hubUpdate.notes ?? undefined}
            onclick={async () => {
              updatingHub = true
              if (!(await run.updateHub(snapshot!.hubUpdate!.version))) updatingHub = false
            }}
          >
            <Icon name="arrow-up" size={13} />
            {updatingHub ? 'Updating…' : `Update to ${snapshot.hubUpdate.version}`}
          </button>
        {/if}
      </span>
      <span title="Revision {snapshot.catalog.revision}">App list: {catalogLabel}</span>
    {/if}
  </footer>
</div>

<SettingsDialog bind:open={settingsOpen} />
<Toasts />
<ConfirmDialog />

<style>
  .shell {
    display: grid;
    grid-template-rows: auto 1fr auto;
    height: 100vh;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 16px 28px;
    border-bottom: 1px solid var(--line);
    background: rgb(11 12 16 / 0.7);
    backdrop-filter: blur(10px);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-display);
    font-size: 16px;
    font-weight: 650;
    letter-spacing: -0.01em;
    white-space: nowrap;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 520px;
    margin: 0 8px 0 auto;
    padding: 0 10px 0 12px;
    height: 38px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--card);
    color: var(--text-3);
    transition: border-color 0.15s;
  }
  .search:focus-within {
    border-color: var(--raven);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: none;
    color: var(--text);
    font: inherit;
  }
  .search input::placeholder {
    color: var(--text-3);
  }

  main {
    overflow-y: auto;
    padding: 28px;
  }
  .loading {
    color: var(--text-3);
  }
  .intro {
    display: flex;
    align-items: baseline;
    gap: 14px;
    margin-bottom: 18px;
  }
  .intro h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }
  .intro p {
    margin: 0;
    color: var(--text-3);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 16px;
  }

  .version {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .update {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    margin-block: -3px; /* the bar keeps its height */
    padding: 0 9px;
    border-radius: 999px;
    background: var(--raven);
    color: #0b0c10;
    font-size: 12px;
    font-weight: 600;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 28px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    color: var(--text-3);
  }
</style>
