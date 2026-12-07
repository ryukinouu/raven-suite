<script lang="ts">
  // The hub's settings: search from anywhere, the notification area, Windows start-up and the
  // Start menu. Every change is saved at once.
  import * as api from './api.ts'
  import type { Settings, SettingsView } from './types.ts'
  import { record, shortcutLabel } from './shortcut.ts'
  import { errorText, toast } from './ui.svelte.ts'
  import Icon from './Icon.svelte'

  let { open = $bindable(false) }: { open?: boolean } = $props()

  let view = $state<SettingsView | null>(null)
  let saving = $state(false)
  let recording = $state(false)
  let hint = $state('')
  let closeButton: HTMLButtonElement | undefined = $state()

  $effect(() => {
    if (!open) return
    recording = false
    hint = ''
    api
      .getSettings()
      .then((v) => (view = v))
      .catch((e) => toast(errorText(e), 'error'))
    closeButton?.focus()
  })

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

  // Capture phase: while recording, keys belong to the recorder, not to the rest of the window.
  async function onKeyCapture(e: KeyboardEvent) {
    if (!open) return
    if (!recording) {
      if (e.key === 'Escape') {
        e.stopPropagation()
        open = false
      }
      return
    }
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      recording = false
      hint = ''
      return
    }
    const result = record(e)
    if (result.kind === 'waiting') return
    if (result.kind === 'refused') {
      hint = result.reason
      return
    }
    recording = false
    hint = ''
    if (await save({ searchShortcut: result.shortcut })) toast(`${shortcutLabel(result.shortcut)} now opens search.`)
  }
</script>

<svelte:window onkeydowncapture={onKeyCapture} />

{#if open}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && !recording && (open = false)}>
    <div class="panel" role="dialog" aria-modal="true" aria-labelledby="settings-title">
      <header>
        <h2 id="settings-title">Settings</h2>
        <button class="icon-button" title="Close" aria-label="Close" bind:this={closeButton} onclick={() => (open = false)}>
          <Icon name="x" />
        </button>
      </header>

      {#if !view}
        <p class="muted">Loading…</p>
      {:else}
        <section>
          <h3>Search from anywhere</h3>
          <p class="muted">A key combination that opens Raven Suite with the search box ready, whatever program you are in.</p>
          <div class="shortcut-row">
            {#if recording}
              <span class="keys recording" aria-live="polite">Press the keys…</span>
              <button class="ghost" onclick={() => ((recording = false), (hint = ''))}>Cancel</button>
            {:else if view.searchShortcut}
              <span class="keys"><kbd>{shortcutLabel(view.searchShortcut)}</kbd></span>
              <button class="ghost" disabled={saving} onclick={startRecording}>Change</button>
              <button class="ghost" disabled={saving} onclick={() => save({ searchShortcut: null })}>Turn off</button>
            {:else}
              <span class="keys muted">Off</span>
              <button class="ghost" disabled={saving} onclick={startRecording}>Choose keys</button>
            {/if}
          </div>
          {#if hint}<p class="hint">{hint}</p>{/if}
          {#if view.shortcutError && !recording}<p class="error">{view.shortcutError}</p>{/if}
        </section>

        <section>
          <h3>When the window is closed</h3>
          <label class="toggle">
            <input type="checkbox" role="switch" checked={view.keepInTray} disabled={saving}
              onchange={(e) => save({ keepInTray: e.currentTarget.checked })} />
            <span class="switch" aria-hidden="true"></span>
            <span class="text">
              Keep Raven Suite running in the notification area
              <small>Open it again from its icon by the clock, or with the search keys. Quit it from the icon's menu.</small>
            </span>
          </label>
        </section>

        <section>
          <h3>Windows</h3>
          <label class="toggle">
            <input type="checkbox" role="switch" checked={view.startWithWindows} disabled={saving}
              onchange={(e) => save({ startWithWindows: e.currentTarget.checked })} />
            <span class="switch" aria-hidden="true"></span>
            <span class="text">
              Start Raven Suite when you sign in
              <small>It starts in the notification area, without opening its window.</small>
            </span>
          </label>
          <label class="toggle">
            <input type="checkbox" role="switch" checked={view.startMenu} disabled={saving}
              onchange={(e) => save({ startMenu: e.currentTarget.checked })} />
            <span class="switch" aria-hidden="true"></span>
            <span class="text">
              Add installed apps to the Start menu
              <small>They appear in Start under Raven Suite with their own names and icons, and start through Raven Suite.</small>
            </span>
          </label>
          {#if !view.systemIntegration}
            <p class="hint">This is a development build: it saves these choices but leaves the Start menu and the start-up list alone.</p>
          {/if}
        </section>
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: rgb(5 6 9 / 0.62);
    backdrop-filter: blur(3px);
    animation: fade 0.15s ease-out;
  }
  .panel {
    width: min(540px, calc(100vw - 48px));
    max-height: calc(100vh - 48px);
    overflow-y: auto;
    padding: 18px 22px 22px;
    border: 1px solid var(--line-2);
    border-radius: 16px;
    background: var(--menu);
    box-shadow: 0 30px 60px -20px rgb(0 0 0 / 0.8);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 4px;
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 18px;
    font-weight: 650;
  }
  section {
    padding: 14px 0;
    border-top: 1px solid var(--line);
  }
  section:first-of-type {
    border-top: 0;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 13.5px;
    font-weight: 620;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .muted {
    color: var(--text-3);
  }
  .hint {
    margin-top: 8px;
    color: var(--text-2);
    font-size: 12.5px;
  }
  .error {
    margin-top: 8px;
    color: var(--danger);
    font-size: 12.5px;
  }
  .shortcut-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
  }
  .keys {
    min-width: 150px;
    margin-right: auto;
  }
  .keys kbd {
    font-size: 13px;
    padding: 4px 9px;
  }
  .keys.recording {
    color: var(--raven);
    font-weight: 600;
  }

  .toggle {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 8px 0;
    cursor: pointer;
  }
  .toggle input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .switch {
    flex: none;
    position: relative;
    width: 36px;
    height: 20px;
    margin-top: 1px;
    border-radius: 999px;
    background: var(--line-2);
    transition: background 0.15s;
  }
  .switch::after {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--text-2);
    transition: transform 0.15s, background 0.15s;
  }
  .toggle input:checked + .switch {
    background: var(--raven);
  }
  .toggle input:checked + .switch::after {
    transform: translateX(16px);
    background: #0b0c10;
  }
  .toggle input:focus-visible + .switch {
    outline: 2px solid var(--raven);
    outline-offset: 2px;
  }
  .toggle input:disabled + .switch {
    opacity: 0.6;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .text small {
    color: var(--text-3);
    font-size: 12.5px;
    line-height: 1.45;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
