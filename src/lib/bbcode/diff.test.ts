import { describe, expect, it } from 'vitest';
import { computeLineDiff, hasDiffChanges } from './diff';

describe('computeLineDiff', () => {
  it('detects added, removed, and unchanged lines', () => {
    const diff = computeLineDiff('line1\nold\nline3', 'line1\nnew\nline3\nline4');
    expect(hasDiffChanges(diff)).toBe(true);
    expect(diff.filter((d) => d.kind === 'removed').map((d) => d.text)).toEqual(['old']);
    expect(diff.filter((d) => d.kind === 'added').map((d) => d.text)).toEqual(['new', 'line4']);
  });

  it('shows new text without a phantom removed line', () => {
    expect(computeLineDiff('', 'New release')).toEqual([{ kind: 'added', text: 'New release' }]);
    expect(computeLineDiff('Old summary', '')).toEqual([{ kind: 'removed', text: 'Old summary' }]);
  });

  it('reports no changes for identical text', () => {
    const diff = computeLineDiff('same\ntext', 'same\ntext');
    expect(hasDiffChanges(diff)).toBe(false);
  });
});
