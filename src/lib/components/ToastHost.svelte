<script lang="ts">
  import { appStore } from '../stores/app.svelte';
</script>

{#if appStore.toasts.length > 0}
  <div class="toast-host" aria-live="polite">
    {#each appStore.toasts as toast (toast.id)}
      <div class="toast toast-{toast.kind}">
        <span>{toast.text}</span>
        <button class="toast-close" onclick={() => appStore.dismissToast(toast.id)}>x</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-host {
    position: fixed;
    right: 14px;
    bottom: 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    z-index: 200;
    max-width: 340px;
  }
  .toast {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 10px;
    border-radius: var(--r-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    font-size: var(--font-size-sm);
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.35);
  }
  .toast-success {
    border-left: 3px solid var(--success);
  }
  .toast-warning {
    border-left: 3px solid var(--warning);
  }
  .toast-error {
    border-left: 3px solid var(--danger);
  }
  .toast-info {
    border-left: 3px solid var(--info);
  }
  .toast-close {
    background: transparent;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
    font-weight: 700;
  }
</style>
