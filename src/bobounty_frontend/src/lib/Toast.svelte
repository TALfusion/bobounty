<script>
  import { getToasts, dismiss } from './toast.svelte.js';

  const toasts = $derived(getToasts());
</script>

{#if toasts.length > 0}
  <div class="toast-container">
    {#each toasts as t (t.id)}
      <div class="toast toast-{t.type}" role="alert" aria-live="assertive">
        <span class="toast-msg">{t.message}</span>
        <button class="toast-close" onclick={() => dismiss(t.id)} aria-label="Close">&times;</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-container {
    position: fixed;
    top: 72px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 10000;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 18px;
    border-radius: 10px;
    font-size: 13px;
    font-weight: 600;
    backdrop-filter: blur(12px);
    border: 1px solid rgba(232,185,49,0.08);
    box-shadow: 0 8px 32px rgba(0,0,0,0.4);
    animation: toastIn 0.25s ease-out;
    white-space: nowrap;
  }
  .toast-info {
    background: rgba(212,168,67,0.15);
    color: var(--accent-light, #e4c566);
    border-color: rgba(212,168,67,0.25);
  }
  .toast-success {
    background: rgba(34,197,94,0.15);
    color: var(--green, #22c55e);
    border-color: rgba(34,197,94,0.25);
  }
  .toast-error {
    background: rgba(239,68,68,0.15);
    color: var(--red, #ef4444);
    border-color: rgba(239,68,68,0.25);
  }
  .toast-msg { flex: 1; }
  .toast-close {
    background: none;
    border: none;
    color: inherit;
    font-size: 18px;
    cursor: pointer;
    opacity: 0.6;
    padding: 0 2px;
    line-height: 1;
  }
  .toast-close:hover { opacity: 1; }
  @keyframes toastIn {
    from { opacity: 0; transform: translateY(-12px); }
    to { opacity: 1; transform: translateY(0); }
  }
</style>
