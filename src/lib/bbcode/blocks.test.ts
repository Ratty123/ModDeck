import { describe, expect, it } from 'vitest';
import { applyReusableBlockReplacement } from './blocks';

describe('applyReusableBlockReplacement', () => {
  it('replaces matching block content cleanly', () => {
    const desc = '[heading]Overview[/heading]\nHello\n\n[b]Support:[/b] Discord v1';
    const res = applyReusableBlockReplacement(
      desc,
      '[b]Support:[/b] Discord v1',
      '[b]Support:[/b] Discord v2',
    );
    expect(res.matched).toBe(true);
    expect(res.matchCount).toBe(1);
    expect(res.updatedDescription).toContain('Discord v2');
  });

  it('leaves unrelated descriptions untouched', () => {
    const desc = 'Unrelated description';
    const res = applyReusableBlockReplacement(desc, 'Old block', 'New block');
    expect(res.matched).toBe(false);
    expect(res.updatedDescription).toBe(desc);
  });
});
