<script lang="ts">
  // Home: every app as a card, with a welcome while nothing is installed yet.
  import { onMount } from 'svelte'
  import * as api from './api.ts'
  import type { Progress, Snapshot } from './types.ts'
  import { shortcutLabel } from './shortcut.ts'
  import { busy } from './ui.svelte.ts'
  import * as run from './run.ts'
  import AppCard from './AppCard.svelte'
  import Icon from './Icon.svelte'
  import Logo from './Logo.svelte'

  let { snapshot, progress }: { snapshot: Snapshot; progress: Record<string, Progress> } = $props()

  const installed = $derived(snapshot.apps.filter((a) => a.installState === 'installed').length)
  const running = $derived(snapshot.apps.filter((a) => a.running).length)
  const updates = $derived(snapshot.apps.filter((a) => a.updateAvailable && a.installState === 'installed').length)
  const summary = $derived(
    installed === 0
      ? 'Nothing installed yet'
      : [
          `${installed} installed`,
          running ? `${running} running` : '',
          updates ? `${updates} ${updates === 1 ? 'update' : 'updates'} available` : '',
        ]
          .filter(Boolean)
          .join(' · '),
  )

  /** The keys that open search from any program, for the tip under the cards. */
  let searchKeys = $state<string | null>(null)
  onMount(() => {
    api
      .getSettings()
      .then(
        (s) =>
          (searchKeys =
            s.searchShortcut && !s.shortcutError && !s.searchKeysUnavailable
              ? shortcutLabel(s.searchShortcut, snapshot.platform)
              : null),
      )
      .catch(() => {})
  })
</script>

<div class="page">
  <header class="head">
    <div>
      <h1 class="page-title">Your apps</h1>
      <p class="page-sub">{summary}</p>
    </div>
    <button class="btn btn-ghost btn-s" disabled={busy.checking} onclick={run.checkUpdates}>
      <Icon name="refresh" size={14} spin={busy.checking} />
      {busy.checking ? 'Checking…' : 'Check for updates'}
    </button>
  </header>

  {#if installed === 0}
    <section class="welcome">
      <Logo size={44} />
      <div>
        <h2>Welcome to Raven Suite</h2>
        <p>
          Pick an app below and press <strong>Install</strong>. Raven Suite downloads it, checks the download and keeps
          it up to date. If you already have one of the apps, open its page and choose
          <strong>Use a copy I already have</strong>.
        </p>
      </div>
    </section>
  {/if}

  <div class="grid">
    {#each snapshot.apps as app (app.id)}
      <AppCard {app} progress={progress[app.id]} />
    {/each}
  </div>

  {#if searchKeys}
    <p class="tip">
      <Icon name="keyboard" size={15} />
      <span>Press <kbd>{searchKeys}</kbd> in any program to find and start an app.</span>
    </p>
  {/if}
</div>

<style>
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 22px;
  }

  .welcome {
    display: flex;
    align-items: center;
    gap: 18px;
    margin-bottom: 18px;
    padding: 18px 22px;
    border: 1px solid transparent;
    border-radius: var(--radius-l);
    background:
      linear-gradient(100deg, color-mix(in srgb, var(--violet) 13%, transparent), color-mix(in srgb, var(--teal) 6%, transparent) 70%, transparent) padding-box,
      linear-gradient(var(--ink-2), var(--ink-2)) padding-box,
      linear-gradient(115deg, color-mix(in srgb, var(--sheen-1) 45%, transparent), rgb(var(--tint) / 0.06) 60%, color-mix(in srgb, var(--sheen-3) 30%, transparent)) border-box;
  }
  .welcome h2 {
    font-size: 17px;
  }
  .welcome p {
    margin-top: 4px;
    max-width: 640px;
    color: var(--text-2);
  }
  .welcome strong {
    color: var(--text);
    font-weight: 600;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 16px;
  }

  .tip {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    margin-top: 26px;
    color: var(--text-3);
    font-size: 12.5px;
  }
</style>
