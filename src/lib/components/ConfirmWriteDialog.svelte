<script lang="ts">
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

  function lineClass(line: DiffLine): string {
    if (line.kind === 'added') return 'diff-added';
    if (line.kind === 'removed') return 'diff-removed';
    return 'diff-unchanged';
  }
</script>

{#if open}
  <div class="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="confirm-write-title">
    <div class="modal-card">
      <div class="modal-header">
        <h2 id="confirm-write-title">{title}</h2>
        <span class="endpoint-pill">{endpointLabel}</span>
      </div>

      {#if targetLabel}
        <p class="target-line"><strong>Target:</strong> {targetLabel}</p>
      {/if}
      <p class="desc-line">{description}</p>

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

      <div class="modal-actions">
        <button class="btn" onclick={onCancel} disabled={busy}>Cancel</button>
        <button class="btn btn-primary" onclick={onConfirm} disabled={busy}>
          {busy ? 'Sending...' : confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 300;
    padding: 16px;
  }
  .modal-card {
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: var(--r-lg);
    width: min(720px, 100%);
    max-height: 86vh;
    overflow-y: auto;
    padding: 14px 16px;
  }
  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 8px;
  }
  .modal-header h2 {
    margin: 0;
    font-size: 14px;
  }
  .endpoint-pill {
    font-family: var(--font-mono);
    font-size: 11px;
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
    font-size: 11.5px;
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
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
</style>
