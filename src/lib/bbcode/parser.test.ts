import { describe, expect, it } from 'vitest';
import { renderBbcode } from './parser';

describe('renderBbcode', () => {
  it('escapes raw and entity-encoded script tags to prevent XSS', () => {
    const out = renderBbcode(
      '<script>alert(1)</script>&lt;script&gt;alert(2)&lt;/script&gt;<img src=x onerror=alert(1)>[b]Safe[/b]',
    );
    expect(out).not.toContain('<script>');
    expect(out).not.toContain('<img src=x');
    expect(out).toContain('&lt;script&gt;alert(1)&lt;/script&gt;');
    expect(out).toContain('&lt;script&gt;alert(2)&lt;/script&gt;');
    expect(out).toContain('<strong>Safe</strong>');
  });

  it('decodes Nexus &amp; and &#92; entities cleanly', () => {
    const out = renderBbcode('Installation &amp; Updating: bin64&#92;BSX.asi');
    expect(out).toBe('Installation &amp; Updating: bin64\\BSX.asi');
  });

  it('collapses Nexus <br /> line breaks cleanly without literal tags or double spacing', () => {
    const out = renderBbcode('Line one\n<br />Line two<br/>Line three');
    expect(out).not.toContain('&lt;br');
    expect(out).toBe('Line one<br />Line two<br />Line three');
  });

  it('supports img tags with width and height attributes over https', () => {
    const out = renderBbcode('[img width=480,height=620]https://i.imgur.com/Cq4P8Gt.gif[/img]');
    expect(out).toContain('<img class="bb-img" src="https://i.imgur.com/Cq4P8Gt.gif" width="480" height="620"');
  });

  it('rejects javascript: URLs and non-https images', () => {
    const out = renderBbcode(
      '[url=javascript:alert(1)]Click[/url] [img]http://insecure.example/x.png[/img]',
    );
    expect(out).not.toContain('javascript:');
    expect(out).toContain('Click');
    expect(out).toContain('[blocked image URL]');
  });

  it('strips [/*] list item closers and renders ordered/unordered lists cleanly', () => {
    const out = renderBbcode(
      '[list][*]One[/*]\n[*]Two[/*][/list][list=1][*]First[/*][/list][quote=User]Hi[/quote][code][b]raw[/b][/code]',
    );
    expect(out).not.toContain('[/*]');
    expect(out).toContain('<ul class="bb-list"><li>One</li><li>Two</li></ul>');
    expect(out).toContain('<ol class="bb-list"><li>First</li></ol>');
    expect(out).toContain('User wrote:');
    expect(out).toContain('<pre class="bb-code"><code>[b]raw[/b]</code></pre>');
  });
});
