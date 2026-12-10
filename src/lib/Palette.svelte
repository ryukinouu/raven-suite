<script lang="ts">
  // Search: one box that finds apps, their actions and the hub's own commands. Opens with
  // Ctrl K or "/" in the window, and with the search keys from any program.
  import { tick } from 'svelte'
  import type { Snapshot } from './types.ts'
  import { searchAll, suggestions, type Result } from './search.ts'
  import { COMMANDS } from './commands.ts'
  import { hitVerb, primaryFor } from './format.ts'
  import { closePalette, go, nav } from './nav.svelte.ts'
  import * as run from './run.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'

  let { snapshot }: { snapshot: Snapshot | null } = $props()

  let query = $state('')
  let selected = $state(0)
  let input: HTMLInputElement | undefined = $state()
  let list: HTMLUListElement | undefined = $state()

  const typed = $derived(query.trim().length > 0)
  const results = $derived<Result[]>(
    !snapshot ? [] : typed ? searchAll(snapshot.apps, COMMANDS, query) : suggestions(snapshot.apps, COMMANDS),
  )

  // Opening starts a new search.
  $effect(() => {
    if (!nav.palette) return
    query = ''
    selected = 0
    tick().then(() => input?.focus())
  })

  /** What Enter does on a row, in a word, and whether the row can be chosen. */
  function verb(result: Result): { label: string; disabled: boolean } {
    if (result.kind === 'command') return { label: result.command.verb ?? 'Open', disabled: false }
    const v = hitVerb(result)
    // An app that cannot be started from here still has a page to look at.
    if (!result.action && v.disabled) return { label: 'View', disabled: false }
    return v
  }

  function choose(result: Result) {
    if (verb(result).disabled) return
    closePalette()
    if (result.kind === 'command') {
      switch (result.command.id) {
        case 'home':
          return go({ name: 'home' })
        case 'pro':
          return go({ name: 'pro' })
        case 'settings':
          return go({ name: 'settings' })
        case 'help':
          return go({ name: 'help' })
        case 'check':
          go({ name: 'home' })
          return run.checkUpdates()
      }
      return
    }
    const { app, action } = result
    if (action) return run.launch(app, action.id)
    const primary = primaryFor(app)
    // Installing takes a while: show the app's page, where the download's progress is.
    if (primary.disabled || primary.kind === 'install' || primary.kind === 'reinstall') go({ name: 'app', id: app.id })
    return run.primary(app)
  }

  function move(to: number) {
    if (results.length === 0) return
    selected = (to + results.length) % results.length
    tick().then(() => list?.querySelector('.selected')?.scrollIntoView({ block: 'nearest' }))
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault()
      // The first Esc clears what was typed, the second closes.
      if (query) query = ''
      else closePalette()
    } else if (e.key === 'ArrowDown') {
      e.preventDefault()
      move(selected + 1)
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      move(selected - 1)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      if (results[selected]) choose(results[selected])
    } else if (e.key === 'Tab') {
      e.preventDefault() // focus stays in the box
    }
  }

  const key = (r: Result) => (r.kind === 'command' ? `c/${r.command.id}` : `a/${r.app.id}/${r.action?.id ?? ''}`)
</script>

{#if nav.palette}
  <div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && closePalette()}>
    <div class="panel" role="dialog" aria-modal="true" aria-label="Search">
      <label class="box">
        <Icon name="search" size={17} />
        <input
          bind:this={input}
          bind:value={query}
          oninput={() => (selected = 0)}
          onkeydown={onKey}
          placeholder="Search apps, actions and settings"
          spellcheck="false"
          autocomplete="off"
          role="combobox"
          aria-label="Search apps, actions and settings"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-activedescendant={results[selected] ? `palette-${selected}` : undefined}
        />
        <kbd>Esc</kbd>
      </label>

      {#if results.length === 0}
        <p class="empty">{snapshot ? `Nothing matches “${query.trim()}”.` : 'Loading…'}</p>
      {:else}
        <ul class="results" id="palette-results" role="listbox" aria-label="Results" bind:this={list}>
          {#each results as result, i (key(result))}
            {@const v = verb(result)}
            {#if !typed && (i === 0 || result.kind !== results[i - 1].kind)}
              <li class="group" role="presentation">{result.kind === 'app' ? 'Apps' : 'Raven Suite'}</li>
            {/if}
            <li id="palette-{i}" role="option" aria-selected={i === selected} aria-disabled={v.disabled}>
              <button
                class="result"
                class:selected={i === selected}
                class:disabled={v.disabled}
                tabindex="-1"
                onmousemove={() => (selected = i)}
                onclick={() => choose(result)}
              >
                {#if result.kind === 'command'}
                  <span class="command-icon"><Icon name={result.command.icon} size={16} /></span>
                  <span class="text">
                    <span class="title">{result.command.label}</span>
                    <span class="sub">{result.command.hint}</span>
                  </span>
                {:else}
                  <AppIcon name={result.app.name} accent={result.app.accent} glyph={result.app.glyph} size={32} />
                  <span class="text">
                    <span class="title">
                      {#if result.action}{result.action.label}{:else}{result.app.name}{/if}
                    </span>
                    <span class="sub">
                      {result.action ? `${result.app.name} · ${result.app.product}` : result.app.tagline}
                    </span>
                  </span>
                {/if}
                <span class="verb">
                  {v.label}
                  {#if i === selected && !v.disabled}<kbd>Enter</kbd>{/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}

      <footer>
        <span><kbd>↑</kbd><kbd>↓</kbd> to move</span>
        <span><kbd>Enter</kbd> to choose</span>
        <span><kbd>Esc</kbd> to close</span>
      </footer>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: min(13vh, 96px) 24px 24px;
    background: rgb(4 5 8 / 0.6);
    backdrop-filter: blur(6px);
    animation: fade 0.12s ease-out;
  }
  .panel {
    display: flex;
    flex-direction: column;
    width: min(620px, 100%);
    max-height: 100%;
    overflow: hidden;
    border: 1px solid var(--line-2);
    border-radius: var(--radius-l);
    background: var(--ink-3);
    box-shadow: var(--shadow-pop);
    animation: drop 0.16s ease-out;
  }

  .box {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 54px;
    padding: 0 14px 0 18px;
    border-bottom: 1px solid var(--line);
    color: var(--text-3);
  }
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 16px;
  }
  input::placeholder {
    color: var(--text-3);
  }

  .results {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 6px;
    overflow-y: auto;
    list-style: none;
  }
  .group {
    padding: 8px 12px 4px;
    color: var(--text-3);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }
  .result {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 8px 12px;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .result.selected {
    background: rgb(255 255 255 / 0.07);
  }
  .result.disabled {
    opacity: 0.5;
    cursor: default;
  }
  .command-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    color: var(--text-2);
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .title {
    font-weight: 600;
  }
  .sub {
    overflow: hidden;
    color: var(--text-3);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .verb {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--text-2);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .empty {
    padding: 34px 20px;
    color: var(--text-3);
    text-align: center;
  }

  footer {
    display: flex;
    gap: 18px;
    padding: 9px 16px;
    border-top: 1px solid var(--line);
    color: var(--text-3);
    font-size: 12px;
  }
  footer span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-8px) scale(0.985);
    }
  }
</style>
