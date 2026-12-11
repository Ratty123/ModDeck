<script lang="ts">
  import type { UiError } from '../types/ipc';

  interface Props {
    error: UiError | null;
    onDismiss: () => void;
  }

  let { error, onDismiss }: Props = $props();
</script>

{#if error}
  <div class="error-banner" role="alert">
    <div class="error-content">
      <div class="error-title">
        <span class="error-code">{error.code}</span>
        <span>{error.message}</span>
      </div>
      {#if error.hint}
        <div class="error-hint">{error.hint}</div>
      {/if}
    </div>
    <button class="btn btn-xs" onclick={onDismiss} aria-label="Dismiss error">Dismiss</button>
  </div>
{/if}

<style>
  .error-banner {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
    padding: 7px 10px;
    background: var(--danger-soft);
    border: 1px solid var(--danger);
    border-radius: var(--r-md);
    margin-bottom: 10px;
  }
  .error-title {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 6px;
    font-weight: 600;
    font-size: var(--font-size-sm);
    word-break: break-word;
  }
  .error-code {
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    padding: 1px 5px;
    border-radius: var(--r-sm);
    background: var(--danger);
    color: #fff;
    max-width: 100%;
  }
  .error-hint {
    margin-top: 2px;
    color: var(--text-muted);
    font-size: var(--font-size-xs);
  }
</style>
