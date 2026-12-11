import { describe, expect, it } from 'vitest';
import {
  bbcodeToMarkdown,
  cleanNexusBr,
  cleanNexusMarkup,
  countNexusBr,
  countNexusMarkup,
  markdownToBbcode,
} from './converter';

describe('Nexus BR/entity cleaner and Markdown <-> BBCode converter', () => {
  it('counts and cleans Nexus <br /> tags outside code blocks', () => {
    const raw = 'First\n<br />Second<br/>Third\n[code]<br />keep[/code]';
    expect(countNexusBr(raw)).toBe(2);
    expect(cleanNexusBr(raw)).toBe('First\nSecond\nThird\n[code]<br />keep[/code]');
  });

  it('cleans Nexus entities alongside <br /> tags', () => {
    const raw = 'Docs &amp; Path: bin64&#92;BSX.asi\n<br />Done';
    expect(countNexusMarkup(raw)).toBe(3);
    expect(cleanNexusMarkup(raw)).toBe('Docs & Path: bin64\\BSX.asi\nDone');
  });

  it('converts Markdown headings, lists, links, images, bold, italic, and code to BBCode', () => {
    const md = [
      '# Main Title',
      '## Features',
      '- **Fast** setup',
      '- *Clean* output with [Docs](https://example.com)',
      '![Preview](https://i.imgur.com/test.gif)',
      '---',
      '```txt',
      'raw **not bold**',
      '```',
    ].join('\n');

    const bb = markdownToBbcode(md);
    expect(bb).toContain('[size=5][b]Main Title[/b][/size]');
    expect(bb).toContain('[size=4][b]Features[/b][/size]');
    expect(bb).toContain('[list]\n[*][b]Fast[/b] setup\n[*][i]Clean[/i] output with [url=https://example.com]Docs[/url]\n[/list]');
    expect(bb).toContain('[img]https://i.imgur.com/test.gif[/img]');
    expect(bb).toContain('[line]');
    expect(bb).toContain('[code]\nraw **not bold**\n[/code]');
  });

  it('converts Markdown tables, GitHub alerts, details spoilers, HTML comments, and headingStyle option', () => {
    const md = [
      '<!-- hidden comment -->',
      '## Install',
      '',
      '> [!WARNING]',
      '> Back up your saves.',
      '',
      '| File | Role |',
      '| --- | --- |',
      '| BSX.asi | Core loader |',
      '',
      '<details><summary>Files</summary>',
      '***Important*** detail',
      '</details>',
    ].join('\n');

    const bb = markdownToBbcode(md, { headingStyle: 'heading' });
    expect(bb).not.toContain('hidden comment');
    expect(bb).toContain('[heading]Install[/heading]');
    expect(bb).toContain('[quote]\n[b]Warning:[/b]\nBack up your saves.\n[/quote]');
    expect(bb).toContain('[list]\n[*][b]File:[/b] BSX.asi | [b]Role:[/b] Core loader\n[/list]');
    expect(bb).toContain('[spoiler]\n[b]Files[/b]\n[b][i]Important[/i][/b] detail\n[/spoiler]');
  });

  it('converts Nexus BBCode back to Markdown cleanly stripping [/*] and entities', () => {
    const bb =
      '[b][size=4]Docs &amp; Setup[/size][/b]\n<br />Path: bin64&#92;BSX.asi [b]now[/b]!\n[list][*]One[/*]\n[*]Two[/*][/list]\n[url=https://example.com]Link[/url]';
    const md = bbcodeToMarkdown(bb);
    expect(md).toContain('## Docs & Setup');
    expect(md).toContain('Path: bin64\\BSX.asi **now**!');
    expect(md).toContain('- One\n- Two');
    expect(md).not.toContain('[/*]');
    expect(md).toContain('[Link](https://example.com)');
  });
});
