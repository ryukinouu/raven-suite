<script lang="ts">
  import { dismiss, toasts } from './ui.svelte.ts'
  import Icon from './Icon.svelte'
</script>

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast {t.tone}" role={t.tone === 'error' ? 'alert' : 'status'}>
      <span>{t.text}</span>
      <button class="icon-button" aria-label="Dismiss" onclick={() => dismiss(t.id)}><Icon name="x" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 20px;
    bottom: 44px;
    z-index: 50;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 420px;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 10px 12px 14px;
    border: 1px solid var(--line-2);
    border-left: 3px solid var(--raven-light);
    border-radius: 10px;
    background: var(--menu);
    box-shadow: 0 16px 36px -14px rgb(0 0 0 / 0.75);
    line-height: 1.45;
    animation: rise 0.18s ease-out;
  }
  .toast.error {
    border-left-color: var(--danger);
  }
  .toast span {
    flex: 1;
  }
  .toast .icon-button {
    width: 24px;
    height: 24px;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
