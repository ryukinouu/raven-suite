<script lang="ts">
  // The hub's settings: search from anywhere, the notification area (macOS: the menu bar),
  // starting at sign-in and the Start menu (Linux: the app menu), the look (a thank-you to
  // supporters), what Discord is told; and what version this is. Every change is saved at once.
  import { onMount } from 'svelte'
  import * as api from './api.ts'
  import type { PresenceView, Settings, SettingsView, Snapshot } from './types.ts'
  import { FONTS, THEMES, canChoose, fontOpen, look, themeOpen } from './appearance.ts'
  import { choose } from './appearance.svelte.ts'
  import { NO_GAME, gameChoice, presenceLine } from './presence.ts'
  import { systemName, trayPlace } from './platform.ts'
  import { record, shortcutLabel } from './shortcut.ts'
  import { busy, errorText, toast } from './ui.svelte.ts'
  import { go } from './nav.svelte.ts'
  import * as run from './run.ts'
  import Icon from './Icon.svelte'
  import Logo from './Logo.svelte'

  let { snapshot }: { snapshot: Snapshot } = $props()

  let view = $state<SettingsView | null>(null)
  let saving = $state(false)
  let recording = $state(false)
  let hint = $state('')
  let presence = $state<PresenceView | null>(null)

  const platform = $derived(snapshot.platform)
  // Dark, Light and High contrast are everyone's. The other themes and the fonts are Pro's
  // extras: they can be chosen while Pro is on.
  const lookOpen = $derived(canChoose(snapshot.pro))
  // What is marked as chosen is what the window wears: without Pro that is Raven Suite's own
  // look, whatever was chosen while Pro was on (the choice is kept, and is back with Pro).
  const worn = $derived(view ? look(view, snapshot.pro) : null)
  const label = (shortcut: string) => shortcutLabel(shortcut, platform)

  const catalogLabel = $derived(
    {
      bundled: 'The list that came with Raven Suite',
      cached: 'The last list downloaded (offline)',
      online: 'Up to date',
    }[snapshot.catalog.source],
  )

  onMount(() => {
    api
      .getSettings()
      .then((v) => (view = v))
      .catch((e) => toast(errorText(e), 'error'))
    api
      .getPresence()
      .then((p) => (presence = p))
      .catch(() => {})
    const unlisten = api.onPresenceChanged((p) => (presence = p))
    return () => unlisten.then((stop) => stop())
  })

  async function pickLook(change: { theme?: string; font?: string }) {
    if (!view) return
    if (change.theme && !themeOpen(change.theme, snapshot.pro)) return
    if (change.font && !fontOpen(change.font, snapshot.pro)) return
    if (await save(change)) choose({ theme: view.theme, font: view.font })
  }

  async function pickGame(id: string) {
    if (!presence) return
    const game = id === NO_GAME ? null : (presence.games.find((g) => g.id === id) ?? null)
    try {
      presence = await api.chooseGame(game)
    } catch (e) {
      toast(errorText(e), 'error')
    }
  }

  async function save(change: Partial<Settings>) {
    if (!view) return false
    saving = true
    try {
      view = await api.setSettings({ ...view, ...change })
      return true
    } catch (e) {
      toast(errorText(e), 'error')
      view = await api.getSettings().catch(() => view)
      return false
    } finally {
      saving = false
    }
  }

  function startRecording() {
    recording = true
    hint = 'Press the keys you want, such as Ctrl+Alt+R. Esc cancels.'
  }
  function stopRecording() {
    recording = false
    hint = ''
  }

  // Capture phase: while recording, keys belong to the recorder, not to the rest of the window.
  async function onKeyCapture(e: KeyboardEvent) {
    if (!recording) return
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey) return stopRecording()
    const result = record(e, platform)
    if (result.kind === 'waiting') return
    if (result.kind === 'refused') {
      hint = result.reason
      return
    }
    stopRecording()
    if (await save({ searchShortcut: result.shortcut })) toast(`${label(result.shortcut)} now opens search.`)
  }
</script>

<svelte:window onkeydowncapture={onKeyCapture} />

<div class="page narrow">
  <h1 class="page-title">Settings</h1>
  <p class="page-sub">Changes are saved as you make them.</p>

  {#if !view}
    <p class="loading">Loading…</p>
  {:else}
    <h2 class="section-title">Search from anywhere</h2>
    <div class="surface rows">
      {#if view.searchKeysUnavailable}
        <div class="row">
          <span class="row-icon"><Icon name="keyboard" size={17} /></span>
          <div class="text">
            <strong>Search keys</strong>
            <span>{view.searchKeysUnavailable}</span>
            {#if view.searchCommand}<code class="command selectable">{view.searchCommand}</code>{/if}
          </div>
        </div>
      {:else}
      <div class="row">
        <span class="row-icon"><Icon name="keyboard" size={17} /></span>
        <div class="text">
          <strong>Search keys</strong>
          <span>Opens Raven Suite's search from any program.</span>
          {#if hint}<span class="hint" aria-live="polite">{hint}</span>{/if}
          {#if view.shortcutError && !recording}<span class="error">{view.shortcutError}</span>{/if}
        </div>
        <div class="controls">
          {#if recording}
            <span class="recording">Press the keys…</span>
            <button class="btn btn-ghost btn-s" onclick={stopRecording}>Cancel</button>
          {:else if view.searchShortcut}
            <kbd class="keys">{label(view.searchShortcut)}</kbd>
            <button class="btn btn-ghost btn-s" disabled={saving} onclick={startRecording}>Change</button>
            <button class="btn btn-quiet btn-s" disabled={saving} onclick={() => save({ searchShortcut: null })}>Turn off</button>
          {:else}
            <span class="off">Off</span>
            <button class="btn btn-ghost btn-s" disabled={saving} onclick={startRecording}>Choose keys</button>
          {/if}
        </div>
      </div>
      {/if}
    </div>

    <h2 class="section-title">{systemName(platform)}</h2>
    <div class="surface rows">
      <label class="row toggle">
        <span class="row-icon"><Icon name="tray" size={17} /></span>
        <span class="text">
          <strong>Keep running when the window is closed</strong>
          <span>Raven Suite stays in {trayPlace(platform)}. Quit it from its icon's menu.</span>
          {#if !view.tray}
            <span class="hint">
              This desktop shows no tray icons, so closing the window quits Raven Suite. (On GNOME, the AppIndicator
              extension adds them.)
            </span>
          {/if}
        </span>
        <input type="checkbox" role="switch" checked={view.keepInTray} disabled={saving}
          onchange={(e) => save({ keepInTray: e.currentTarget.checked })} />
        <span class="switch" aria-hidden="true"></span>
      </label>
      <label class="row toggle">
        <span class="row-icon"><Icon name="power" size={17} /></span>
        <span class="text">
          <strong>{platform === 'windows' ? 'Start when you sign in to Windows' : 'Start when you log in'}</strong>
          <span>
            {view.tray
              ? `It starts in ${platform === 'windows' ? 'the notification area' : trayPlace(platform)}, without opening its window.`
              : 'It starts without opening its window: open it from the app menu.'}
          </span>
        </span>
        <input type="checkbox" role="switch" checked={view.startWithWindows} disabled={saving}
          onchange={(e) => save({ startWithWindows: e.currentTarget.checked })} />
        <span class="switch" aria-hidden="true"></span>
      </label>
      {#if platform !== 'macos'}
        <label class="row toggle">
          <span class="row-icon"><Icon name="grid" size={17} /></span>
          <span class="text">
            {#if platform === 'windows'}
              <strong>Add installed apps to the Start menu</strong>
              <span>They appear in Start under Raven Suite with their own names, and start through Raven Suite.</span>
            {:else}
              <strong>Add installed apps to the app menu</strong>
              <span>
                They appear in your desktop's app menu with their own names, and start through Raven Suite. Raven Suite
                is added there too.
              </span>
            {/if}
          </span>
          <input type="checkbox" role="switch" checked={view.startMenu} disabled={saving}
            onchange={(e) => save({ startMenu: e.currentTarget.checked })} />
          <span class="switch" aria-hidden="true"></span>
        </label>
      {/if}
    </div>
    {#if !view.systemIntegration}
      <p class="note">
        {platform === 'windows'
          ? 'This is a development build: it saves these choices but leaves the Start menu and the start-up list alone.'
          : 'This is a development build: it saves these choices but leaves the app menu and starting at login alone.'}
      </p>
    {/if}

    <h2 class="section-title">Look</h2>
    <div class="surface rows">
      <div class="row top">
        <span class="row-icon"><Icon name="palette" size={17} /></span>
        <div class="text">
          <strong>Theme</strong>
          <span>The colours of the whole window: the themes of Read's reader on the PSP.</span>
          <div class="choices" role="radiogroup" aria-label="Theme">
            {#each THEMES as t (t.id)}
              <button
                class="choice"
                role="radio"
                aria-checked={worn?.theme === t.id}
                title={t.about}
                disabled={!themeOpen(t.id, snapshot.pro) || saving}
                onclick={() => pickLook({ theme: t.id })}
              >
                <span class="swatch" data-theme={t.id} aria-hidden="true">
                  <span class="swatch-side"></span>
                  <span class="swatch-page">
                    <span class="swatch-card"><span class="swatch-text">Aa</span><span class="swatch-dot"></span></span>
                  </span>
                </span>
                <span class="choice-name">{t.name}{#if !t.free}<span class="pro-badge">PRO</span>{/if}</span>
              </button>
            {/each}
          </div>
        </div>
      </div>
      <div class="row top">
        <span class="row-icon"><Icon name="type" size={17} /></span>
        <div class="text">
          <strong>Font</strong>
          <span>The letters of the whole window: the fonts of Read's reader, and your system's own.</span>
          <div class="choices" role="radiogroup" aria-label="Font">
            {#each FONTS as f (f.id)}
              <button
                class="choice"
                role="radio"
                aria-checked={worn?.font === f.id}
                title={f.about}
                disabled={!fontOpen(f.id, snapshot.pro) || saving}
                onclick={() => pickLook({ font: f.id })}
              >
                <span class="letters" data-font={f.id} aria-hidden="true">Aa</span>
                <span class="choice-name">{f.name}{#if f.id !== 'default'}<span class="pro-badge">PRO</span>{/if}</span>
              </button>
            {/each}
          </div>
        </div>
      </div>
      {#if !lookOpen}
        <div class="row">
          <span class="row-icon"><Icon name="sparkle" size={17} /></span>
          <div class="text">
            <strong>A thank-you to supporters</strong>
            <span>
              {snapshot.pro.hasKey
                ? 'The other themes and the fonts come with Raven Suite Pro, which needs a look on this PC. Your choice is kept, and is back when Pro is.'
                : 'Dark, Light and High contrast are for everyone. The other themes and the fonts come with Raven Suite Pro, the way to support the project.'}
            </span>
          </div>
          <div class="controls">
            <button class="btn btn-ghost btn-s" onclick={() => go({ name: 'pro' })}>See Pro</button>
          </div>
        </div>
      {/if}
    </div>

    <h2 class="section-title">Discord</h2>
    <div class="surface rows">
      <label class="row toggle">
        <span class="row-icon"><Icon name="chat" size={17} /></span>
        <span class="text">
          <strong>Show what you play on Discord</strong>
          <span>While Project or Connect is open, your Discord profile shows the game on your PSP.</span>
          {#if presence}<span class="status" aria-live="polite">{presenceLine(presence)}</span>{/if}
        </span>
        <input type="checkbox" role="switch" checked={view.discordPresence} disabled={saving}
          onchange={(e) => save({ discordPresence: e.currentTarget.checked })} />
        <span class="switch" aria-hidden="true"></span>
      </label>
      {#if view.discordPresence && presence}
        <div class="row">
          <span class="row-icon"><Icon name="gamepad" size={17} /></span>
          <div class="text">
            <strong>When no game is found</strong>
            {#if presence.games.length}
              <span>
                Choose the game yourself, from the games on the memory stick Manage last read. It is shown until you
                choose again or close Raven Suite.
              </span>
            {:else}
              <span>
                You can choose the game yourself once Manage has read your memory stick: open Manage with the PSP
                connected, and its games are listed here.
              </span>
            {/if}
          </div>
          {#if presence.games.length}
            <div class="controls">
              <select aria-label="Game to show" value={gameChoice(presence)} onchange={(e) => pickGame(e.currentTarget.value)}>
                <option value={NO_GAME}>No game</option>
                {#each presence.games as game (game.id)}
                  <option value={game.id}>{game.title}</option>
                {/each}
              </select>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}

  <h2 class="section-title">About</h2>
  <div class="surface rows">
    <div class="row">
      <Logo size={34} />
      <div class="text">
        <strong>Raven Suite {snapshot.hubVersion}</strong>
        <span>
          {snapshot.hubUpdate ? `Version ${snapshot.hubUpdate.version} is available.` : 'Updates install from here when there is one.'}
        </span>
      </div>
      <div class="controls">
        {#if snapshot.hubUpdate}
          <button class="btn btn-sheen btn-s" disabled={busy.updatingHub} onclick={() => run.updateHub(snapshot.hubUpdate!.version)}>
            <Icon name="arrow-up" size={14} />{busy.updatingHub ? 'Updating…' : `Update to ${snapshot.hubUpdate.version}`}
          </button>
        {/if}
        <button class="btn btn-ghost btn-s" disabled={busy.checking} onclick={run.checkUpdates}>
          <Icon name="refresh" size={14} spin={busy.checking} />{busy.checking ? 'Checking…' : 'Check for updates'}
        </button>
      </div>
    </div>
    <div class="row">
      <span class="row-icon"><Icon name="grid" size={17} /></span>
      <div class="text">
        <strong>App list</strong>
        <span>{catalogLabel} · revision {snapshot.catalog.revision}</span>
      </div>
    </div>
    <div class="row">
      <span class="row-icon"><Icon name="help" size={17} /></span>
      <div class="text">
        <strong>Get help</strong>
        <span>Something wrong, a question or an idea? Send a ticket to the Raven Suite team.</span>
      </div>
      <div class="controls">
        <button class="btn btn-ghost btn-s" onclick={() => go({ name: 'help' })}>Get help</button>
      </div>
    </div>
    <div class="row">
      <span class="row-icon"><Icon name="globe" size={17} /></span>
      <div class="text">
        <strong>Website</strong>
        <span>What the apps do, how to support the project, and the source code.</span>
      </div>
      <div class="controls">
        <button class="btn btn-ghost btn-s" onclick={() => run.website('home')}>Open website<Icon name="external" size={13} /></button>
        <button class="btn btn-quiet btn-s" onclick={() => run.website('source')}>Source code<Icon name="external" size={13} /></button>
      </div>
    </div>
    <div class="row">
      <span class="row-icon"><Icon name="trash" size={17} /></span>
      <div class="text">
        <strong>Uninstall Raven Suite</strong>
        <span>Removes Raven Suite from this {platform === 'macos' ? 'Mac' : 'PC'}. You choose whether the apps it installed and its settings go too.</span>
      </div>
      <div class="controls">
        <button class="btn btn-ghost btn-s" disabled={busy.uninstalling} onclick={() => run.uninstallHub(platform, snapshot.pro)}>
          {busy.uninstalling ? 'Uninstalling…' : 'Uninstall…'}
        </button>
      </div>
    </div>
  </div>
</div>

<style>
  .narrow {
    max-width: 780px;
  }
  .loading {
    margin-top: 24px;
    color: var(--text-3);
  }

  .row-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: rgb(var(--tint) / 0.05);
    color: var(--text-2);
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
  .text .hint {
    margin-top: 4px;
    color: var(--violet-light);
  }
  .text .error {
    margin-top: 4px;
    color: var(--danger);
  }
  .command {
    align-self: flex-start;
    margin-top: 6px;
    padding: 4px 9px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: rgb(var(--tint) / 0.03);
    color: var(--text-2);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .keys {
    margin-right: 4px;
    padding: 3px 9px;
    font-size: 13px;
  }
  .recording {
    margin-right: 4px;
    color: var(--violet-light);
    font-weight: 600;
  }
  .off {
    margin-right: 4px;
    color: var(--text-3);
  }
  .note {
    margin-top: 10px;
    color: var(--text-3);
    font-size: 12.5px;
  }

  /* A row whose text has more under it: the icon stays with the first line. */
  .top {
    align-items: flex-start;
  }
  .text .status {
    margin-top: 4px;
    color: var(--text-2);
  }

  /* The themes and the fonts to choose from: a sample of each, with its name under it. */
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 10px;
  }
  .choice {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 5px 5px 6px;
    border: 1px solid transparent;
    border-radius: 12px;
    background: none;
    color: var(--text-2);
    font: inherit;
    cursor: pointer;
    transition:
      background 0.12s,
      border-color 0.12s;
  }
  .choice:not(:disabled):hover {
    background: rgb(var(--tint) / 0.05);
  }
  .choice[aria-checked='true'] {
    border-color: var(--violet-light);
    background: rgb(var(--tint) / 0.05);
    color: var(--text);
  }
  .choice:disabled {
    cursor: default;
  }
  /* A choice that is shut fades, all but its PRO tag. */
  .choice:disabled:not([aria-checked='true']) :is(.swatch, .letters) {
    opacity: 0.55;
  }
  .choice:disabled:not([aria-checked='true']) .choice-name {
    color: var(--text-3);
  }
  .text .choice-name {
    color: inherit;
    font-size: 12px;
    font-weight: 600;
  }
  /* `.text span` above greys every span in the row: the tag keeps its own colour. */
  .choice-name .pro-badge {
    color: var(--on-fill);
    margin-left: 5px;
    padding: 1px 4px;
    font-size: 8.5px;
    vertical-align: 1px;
  }
  /* A theme's sample: the window in small, in the theme's own colours (themes.css gives them
     to whatever names the theme). */
  .swatch {
    display: flex;
    width: 76px;
    height: 50px;
    overflow: hidden;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--ink-1);
  }
  .swatch-side {
    width: 17px;
    border-right: 1px solid var(--line);
    background: var(--ink-0);
  }
  .swatch-page {
    flex: 1;
    display: grid;
    place-items: center;
  }
  .swatch-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 44px;
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--ink-2);
  }
  .text .swatch-text {
    color: var(--text);
    font-size: 12px;
    font-weight: 650;
  }
  .swatch-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--sheen);
  }
  /* A font's sample. */
  .text .letters {
    display: grid;
    place-items: center;
    width: 62px;
    height: 44px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: rgb(var(--tint) / 0.03);
    color: var(--text);
    font-size: 19px;
    font-weight: 600;
  }

  select {
    max-width: 230px;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--ink-3);
    color: var(--text);
    font: inherit;
    font-size: 13px;
  }
  select:focus-visible {
    outline: 2px solid var(--violet-light);
    outline-offset: 2px;
  }

  .toggle {
    cursor: pointer;
  }
  .toggle:hover {
    background: rgb(var(--tint) / 0.02);
  }
  .toggle input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .switch {
    flex: none;
    position: relative;
    width: 40px;
    height: 23px;
    border-radius: 999px;
    background: var(--ink-4);
    box-shadow: inset 0 0 0 1px var(--line-2);
    transition: background 0.15s;
  }
  .switch::after {
    content: '';
    position: absolute;
    top: 4px;
    left: 4px;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: var(--text-2);
    transition:
      transform 0.15s,
      background 0.15s;
  }
  .toggle input:checked + .switch {
    background: var(--violet);
    box-shadow: none;
  }
  .toggle input:checked + .switch::after {
    transform: translateX(17px);
    background: var(--knob, #fff);
  }
  .toggle input:focus-visible + .switch {
    outline: 2px solid var(--violet-light);
    outline-offset: 2px;
  }
  .toggle input:disabled + .switch {
    opacity: 0.6;
  }
</style>
