<script lang="ts">
  import type { Hit } from './search.ts'
  import { hitVerb } from './format.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'

  let {
    hits,
    selected,
    query,
    onrun,
    onhover,
  }: {
    hits: Hit[]
    selected: number
    query: string
    onrun: (hit: Hit) => void
    onhover: (index: number) => void
  } = $props()
</script>

{#if hits.length === 0}
  <p class="empty">Nothing matches “{query.trim()}”.</p>
{:else}
  <ul class="results" role="listbox" aria-label="Search results">
    {#each hits as hit, i (hit.app.id + '/' + (hit.action?.id ?? ''))}
      {@const verb = hitVerb(hit)}
      <li role="option" aria-selected={i === selected}>
        <button class:selected={i === selected} disabled={verb.disabled} onmouseenter={() => onhover(i)} onclick={() => onrun(hit)}>
          <AppIcon name={hit.app.name} accent={hit.app.accent} size={34} />
          <span class="text">
            <span class="title">
              {#if hit.action}
                <Icon name={hit.action.kind === 'open' ? 'folder' : 'play'} size={13} />{hit.action.label}
              {:else}
                {hit.app.name}
              {/if}
            </span>
            <span class="sub">{hit.action ? `${hit.app.name} · ${hit.app.product}` : hit.app.tagline}</span>
          </span>
          <span class="verb">
            {verb.label}
            {#if i === selected && !verb.disabled}<kbd>Enter</kbd>{/if}
          </span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .empty {
    margin: 48px 0;
    text-align: center;
    color: var(--text-3);
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0 auto;
    padding: 0;
    max-width: 760px;
    list-style: none;
  }
  button {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 14px;
    width: 100%;
    height: auto;
    padding: 10px 14px;
    border: 1px solid transparent;
    border-radius: 12px;
    background: none;
    color: var(--text);
    text-align: left;
    font-weight: 450;
  }
  button.selected {
    border-color: var(--line-2);
    background: var(--card);
  }
  button:disabled {
    opacity: 0.55;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .title {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-weight: 600;
  }
  .sub {
    font-size: 12.5px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .verb {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--text-2);
    white-space: nowrap;
  }
</style>
