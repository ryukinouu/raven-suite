<script lang="ts">
  import { answer, dialog } from './ui.svelte.ts'

  let confirmButton: HTMLButtonElement | undefined = $state()
  $effect(() => {
    if (dialog.current) confirmButton?.focus()
  })
</script>

<svelte:window onkeydown={(e) => dialog.current && e.key === 'Escape' && answer(false)} />

{#if dialog.current}
  {@const d = dialog.current}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && answer(false)}>
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="dialog-title" aria-describedby="dialog-body">
      <h2 id="dialog-title">{d.title}</h2>
      <p id="dialog-body">{d.body}</p>
      <div class="buttons">
        <button class="ghost" onclick={() => answer(false)}>Cancel</button>
        <button class="confirm" class:danger={d.danger} bind:this={confirmButton} onclick={() => answer(true)}>{d.confirm}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    background: rgb(5 6 9 / 0.62);
    backdrop-filter: blur(3px);
    animation: fade 0.15s ease-out;
  }
  .dialog {
    width: min(440px, calc(100vw - 48px));
    padding: 22px;
    border: 1px solid var(--line-2);
    border-radius: 16px;
    background: var(--menu);
    box-shadow: 0 30px 60px -20px rgb(0 0 0 / 0.8);
  }
  h2 {
    margin: 0 0 8px;
    font-family: var(--font-display);
    font-size: 17px;
    font-weight: 620;
  }
  p {
    margin: 0;
    color: var(--text-2);
    line-height: 1.55;
    overflow-wrap: anywhere;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 20px;
  }
  .confirm {
    background: var(--raven);
    color: #0b0c10;
  }
  .confirm.danger {
    background: var(--danger);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
