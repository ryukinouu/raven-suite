<script lang="ts">
  // The window: the sidebar, the page it shows, and what floats above them (search, messages,
  // the confirmation dialog).
  import { onMount } from 'svelte'
  import * as api from './lib/api.ts'
  import type { Progress, Snapshot } from './lib/types.ts'
  import { closePalette, go, nav, openPalette } from './lib/nav.svelte.ts'
  import * as run from './lib/run.ts'
  import { errorText, toast } from './lib/ui.svelte.ts'
  import { loadChosen, wearFor } from './lib/appearance.svelte.ts'
  import Sidebar from './lib/Sidebar.svelte'
  import HomePage from './lib/HomePage.svelte'
  import AppPage from './lib/AppPage.svelte'
  import ProPage from './lib/ProPage.svelte'
  import SettingsPage from './lib/SettingsPage.svelte'
  import HelpPage from './lib/HelpPage.svelte'
  import Palette from './lib/Palette.svelte'
  import Toasts from './lib/Toasts.svelte'
  import ConfirmDialog from './lib/ConfirmDialog.svelte'

  let snapshot = $state<Snapshot | null>(null)
  let progress = $state<Record<string, Progress>>({})
  let main: HTMLElement | undefined = $state()

  const page = $derived(nav.page)
  const app = $derived(page.name === 'app' ? (snapshot?.apps.find((a) => a.id === page.id) ?? null) : null)
  const pageKey = $derived(page.name === 'app' ? `app/${page.id}` : page.name)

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
    loadChosen().catch(() => {})
    return () => unlisten.forEach((u) => u.then((stop) => stop()))
  })

  // The look: what Settings holds, worn while Pro is on.
  $effect(() => wearFor(snapshot?.pro ?? null))

  // A new page starts at its top. An app the list no longer has cannot be shown: go Home.
  $effect(() => {
    void pageKey
    main?.scrollTo(0, 0)
  })
  $effect(() => {
    if (snapshot && page.name === 'app' && !app) go({ name: 'home' })
  })

  // Requests from outside the window: the search keys, a Start-menu shortcut, the tray menu or
  // a link that switches Pro on.
  // Taken only once the apps are known; the first snapshot takes any that came before.
  async function takeRequests() {
    if (!snapshot) return
    for (const request of await api.takeUiRequests()) {
      if (request.kind === 'focus-search') openPalette()
      else if (request.kind === 'notice') toast(request.text, 'error')
      else if (request.kind === 'activate') {
        closePalette()
        run.activateFromLink(request.key, snapshot.pro)
      } else if (request.kind === 'confirm') {
        const asked = snapshot.apps.find((a) => a.id === request.id)
        if (asked) {
          closePalette()
          run.resolveConflict(asked, request)
        }
      }
    }
  }

  function onWindowKey(e: KeyboardEvent) {
    const typing = document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement
    // Ctrl K, and on a Mac Command K as well.
    const command = e.ctrlKey || (snapshot?.platform === 'macos' && e.metaKey)
    if (command && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
      e.preventDefault()
      if (nav.palette) closePalette()
      else openPalette()
    } else if (e.key === '/' && !typing && !e.ctrlKey && !e.altKey) {
      e.preventDefault()
      openPalette()
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="shell">
  <Sidebar {snapshot} />
  <main bind:this={main}>
    {#if !snapshot}
      <p class="loading">Loading…</p>
    {:else}
      {#key pageKey}
        {#if page.name === 'home'}
          <HomePage {snapshot} {progress} />
        {:else if page.name === 'app'}
          {#if app}<AppPage {app} pro={snapshot.pro} platform={snapshot.platform} progress={progress[app.id]} />{/if}
        {:else if page.name === 'pro'}
          <ProPage {snapshot} />
        {:else if page.name === 'help'}
          <HelpPage {snapshot} app={page.app} />
        {:else}
          <SettingsPage {snapshot} />
        {/if}
      {/key}
    {/if}
  </main>
</div>

<Palette {snapshot} />
<Toasts />
<ConfirmDialog />

<style>
  /* The sidebar is the window's own colour, the same as its title bar; the page is a sheet
     laid on it. */
  .shell {
    display: grid;
    grid-template-columns: 224px minmax(0, 1fr);
    height: 100vh;
    background: var(--ink-0);
  }
  /* A container, so pages can lay themselves out by the room they have, not the window's. */
  main {
    container-type: inline-size;
    overflow-y: auto;
    border-top: 1px solid var(--line);
    border-left: 1px solid var(--line);
    border-top-left-radius: 14px;
    background: var(--ink-1);
  }
  .loading {
    padding: 34px 32px;
    color: var(--text-3);
  }
</style>
