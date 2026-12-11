export type DiffKind = 'unchanged' | 'added' | 'removed';

export interface DiffLine {
  kind: DiffKind;
  text: string;
}

export function computeLineDiff(beforeText: string, afterText: string): DiffLine[] {
  const a = beforeText ? beforeText.replace(/\r\n/g, '\n').split('\n') : [];
  const b = afterText ? afterText.replace(/\r\n/g, '\n').split('\n') : [];
  const n = a.length;
  const m = b.length;

  // Bound memory for large Markdown imports and long multi-mod reviews.
  if (n * m > 2000000) {
    return [
      ...a.map((text) => ({ kind: 'removed' as const, text })),
      ...b.map((text) => ({ kind: 'added' as const, text })),
    ];
  }
  // LCS matrix
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      if (a[i] === b[j]) {
        dp[i][j] = 1 + dp[i + 1][j + 1];
      } else {
        dp[i][j] = Math.max(dp[i + 1][j], dp[i][j + 1]);
      }
    }
  }

  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) {
      out.push({ kind: 'unchanged', text: a[i] });
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      out.push({ kind: 'removed', text: a[i] });
      i++;
    } else {
      out.push({ kind: 'added', text: b[j] });
      j++;
    }
  }
  while (i < n) {
    out.push({ kind: 'removed', text: a[i++] });
  }
  while (j < m) {
    out.push({ kind: 'added', text: b[j++] });
  }
  return out;
}

export function hasDiffChanges(lines: DiffLine[]): boolean {
  return lines.some((l) => l.kind !== 'unchanged');
}
