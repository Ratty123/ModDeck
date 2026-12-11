<script lang="ts">
  import type { Snippet } from 'svelte';
  import { computeLineDiff, type DiffLine } from '../bbcode/diff';

  interface DiffSection {
    label: string;
    before: string;
    after: string;
  }

  interface Props {
    open: boolean;
    title: string;
    description: string;
    targetLabel?: string;
    endpointLabel: string;
    summaryBullets?: string[];
    children?: Snippet;
    diffSections?: DiffSection[];
    confirmLabel?: string;
    busy?: boolean;
    onConfirm: () => void | Promise<void>;
    onCancel: () => void;
  }

  let {
    open,
    title,
    description,
    targetLabel = '',
    endpointLabel,
    summaryBullets = [],
    children,
    diffSections = [],
    confirmLabel = 'Confirm & Send to Nexus',
    busy = false,
    onConfirm,
    onCancel,
  }: Props = $props();

  let computedDiffs = $derived(
    diffSections.map((s) => ({
      label: s.label,
      lines: computeLineDiff(s.before, s.after),
    })),
  );

  function show(node: HTMLDialogElement) {
    // The test DOM lacks the native modal API.
    if (node.showModal) node.showModal();
    else node.open = true;
    return { destroy: () => node.close?.() };
  }

  function lineClass(line: DiffLine): string {
    if (line.kind === 'added') return 'diff-added';
    if (line.kind === 'removed') return 'diff-removed';
    return 'diff-unchanged';
  }
</script>

{#if open}
  <dialog
    use:show
    class="modal-card"
    aria-labelledby="confirm-write-title"
    aria-describedby="write-description"
    oncancel={(event) => {
      event.preventDefault();
      if (!busy) onCancel();
    }}
  >
    <div class="modal-header">
      <h2 id="confirm-write-title">{title}</h2>
      <span class="endpoint-pill">{endpointLabel}</span>
    </div>

    <div class="modal-content">
      {#if targetLabel}
        <p class="target-line"><strong>Target:</strong> {targetLabel}</p>
      {/if}
      <p class="desc-line" id="write-description">{description}</p>
      {@render children?.()}

      {#if summaryBullets.length > 0}
        <ul class="summary-list">
          {#each summaryBullets as bullet}
            <li>{bullet}</li>
          {/each}
        </ul>
      {/if}

      {#each computedDiffs as section}
        <div class="diff-section">
          <div class="diff-header">{section.label}</div>
          <div class="diff-box">
            {#each section.lines as line}
              <div class="diff-line {lineClass(line)}">
                <span class="diff-prefix">
                  {line.kind === 'added' ? '+' : line.kind === 'removed' ? '-' : ' '}
                </span>
                <span>{line.text || ' '}</span>
              </div>
            {/each}
          </div>
        </div>
      {/each}
    </div>
    <div class="modal-actions">
      <button class="btn" onclick={onCancel} disabled={busy}>Cancel</button>
      <button class="btn btn-primary" onclick={onConfirm} disabled={busy}>
        {busy ? 'Sending...' : confirmLabel}
      </button>
    </div>
  </dialog>
{/if}

<style>
  .modal-card::backdrop {
    background: rgb(0 0 0 / 65%);
  }
  .modal-card {
    background: var(--bg-elevated);
    color: var(--text);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-lg);
    width: min(740px, 94vw);
    max-height: 89vh;
    padding: 0;
    overflow: hidden;
    overflow-wrap: anywhere;
    box-shadow: 0 16px 70px rgb(0 0 0 / 32%);
  }
  .modal-card[open] {
    display: flex;
    flex-direction: column;
  }
  .modal-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border);
  }
  .modal-header h2 {
    margin: 0;
    font-size: 1.375rem;
    font-weight: 600;
  }
  .modal-content {
    padding: 12px 20px 16px;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .desc-line {
    color: var(--text-muted);
  }
  .summary-list li + li {
    margin-top: 5px;
  }
  .endpoint-pill {
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    padding: 2px 6px;
    border-radius: var(--r-sm);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .target-line,
  .desc-line {
    margin: 4px 0;
    font-size: var(--font-size-sm);
  }
  .summary-list {
    margin: 8px 0;
    padding-left: 18px;
    color: var(--text-muted);
    font-size: var(--font-size-sm);
  }
  .diff-section {
    margin-top: 10px;
  }
  .diff-header {
    font-weight: 600;
    margin-bottom: 4px;
    font-size: var(--font-size-xs);
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .diff-box {
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--bg-input);
    font-family: var(--font-mono);
    font-size: var(--font-size-sm);
    max-height: 220px;
    overflow: auto;
    padding: 6px;
  }
  .diff-line {
    display: flex;
    gap: 6px;
    white-space: pre-wrap;
    word-break: break-word;
    padding: 1px 4px;
  }
  .diff-added {
    background: var(--success-soft);
    color: var(--success);
  }
  .diff-removed {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .diff-unchanged {
    color: var(--text-muted);
  }
  .diff-prefix {
    user-select: none;
    width: 1ch;
    flex-shrink: 0;
  }
  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 14px 20px;
    border-top: 1px solid var(--border);
  }
</style>
