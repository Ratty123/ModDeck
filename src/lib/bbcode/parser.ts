function escapeHtml(raw: string): string {
  return raw
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

/**
 * Decodes HTML entities that Nexus Mods stores inside BBCode descriptions
 * (such as `&amp;`, `&#92;`, `&#39;`, `&quot;`, `&nbsp;`, and numeric entities).
 * Must always be followed by `escapeHtml` before rendering into the DOM.
 */
export function decodeNexusEntities(text: string): string {
  if (!text) return '';
  return text
    .replace(/&nbsp;/gi, ' ')
    .replace(/&quot;/gi, '"')
    .replace(/&apos;/gi, "'")
    .replace(/&lt;/gi, '<')
    .replace(/&gt;/gi, '>')
    .replace(/&#x([0-9a-fA-F]+);/g, (full, hex: string) => {
      const code = Number.parseInt(hex, 16);
      return isValidDisplayCodePoint(code) ? String.fromCodePoint(code) : full;
    })
    .replace(/&#(\d+);/g, (full, dec: string) => {
      const code = Number.parseInt(dec, 10);
      return isValidDisplayCodePoint(code) ? String.fromCodePoint(code) : full;
    })
    .replace(/&amp;/gi, '&');
}

function isValidDisplayCodePoint(code: number): boolean {
  return (
    code === 0x09 ||
    code === 0x0a ||
    code === 0x0d ||
    (code >= 0x20 && code <= 0x10ffff && !(code >= 0xd800 && code <= 0xdfff))
  );
}

function isSafeHttpUrl(raw: string): boolean {
  try {
    const u = new URL(raw.trim());
    return u.protocol === 'https:' || u.protocol === 'http:';
  } catch {
    return false;
  }
}

function isSafeHttpsUrl(raw: string): boolean {
  try {
    const u = new URL(raw.trim());
    return u.protocol === 'https:';
  } catch {
    return false;
  }
}

function sanitizeColor(raw: string): string | null {
  const trimmed = raw.trim();
  if (/^#[0-9a-fA-F]{3,8}$/.test(trimmed) || /^[a-zA-Z]{2,20}$/.test(trimmed)) {
    return trimmed;
  }
  return null;
}

function sanitizeFont(raw: string): string | null {
  const trimmed = raw.trim().replace(/^['"]|['"]$/g, '');
  if (/^[a-zA-Z0-9 ,_-]{1,40}$/.test(trimmed)) {
    return trimmed;
  }
  return null;
}

function parseImgDimensions(attrStr: string | undefined): { width?: number; height?: number } {
  if (!attrStr) return {};
  const cleaned = attrStr.trim();
  const shortMatch = cleaned.match(/^=\s*(\d{1,4})\s*x\s*(\d{1,4})$/i);
  if (shortMatch) {
    return {
      width: clampDim(Number(shortMatch[1])),
      height: clampDim(Number(shortMatch[2])),
    };
  }
  const wMatch = cleaned.match(/width\s*=\s*(\d{1,4})/i);
  const hMatch = cleaned.match(/height\s*=\s*(\d{1,4})/i);
  return {
    width: wMatch ? clampDim(Number(wMatch[1])) : undefined,
    height: hMatch ? clampDim(Number(hMatch[1])) : undefined,
  };
}

function clampDim(val: number): number | undefined {
  if (!Number.isFinite(val) || val < 1) return undefined;
  return Math.min(2000, Math.round(val));
}

/**
 * Renders BBCode to strictly sanitized HTML for previewing Nexus mod descriptions,
 * bug reports, and replies. Normalizes Nexus `<br />` breaks and HTML entities,
 * strips `[/*]` list item closers, and re-escapes all raw HTML against XSS.
 */
export function renderBbcode(input: string): string {
  if (!input) return '';

  // Extract [code] blocks first so inner BBCode tags stay literal while entities decode cleanly.
  const codeBlocks: string[] = [];
  let text = input.replace(/\[code\]([\s\S]*?)\[\/code\]/gi, (_m, inner: string) => {
    const idx = codeBlocks.length;
    const decoded = decodeNexusEntities(inner);
    codeBlocks.push(`<pre class="bb-code"><code>${escapeHtml(decoded)}</code></pre>`);
    return `\u0000CODEBLOCK_${idx}\u0000`;
  });

  // Collapse Nexus-style `\n<br />` or `<br />\n` line breaks into a single newline.
  text = text
    .replace(/\r?\n[ \t]*<br\s*\/?>/gi, '\n')
    .replace(/<br\s*\/?>[ \t]*\r?\n/gi, '\n')
    .replace(/<br\s*\/?>/gi, '\n');

  // Decode Nexus-stored HTML entities (`&amp;`, `&#92;`, `&#39;`), then escape raw HTML once.
  text = decodeNexusEntities(text);
  text = escapeHtml(text);

  // Horizontal rule
  text = text.replace(/\[line\]/gi, '<hr class="bb-line" />');

  // Headings
  text = text.replace(/\[heading\]([\s\S]*?)\[\/heading\]/gi, '<h3 class="bb-heading">$1</h3>');

  // Inline and block formatting (loop handles nested tags cleanly)
  for (let i = 0; i < 5; i++) {
    text = text
      .replace(/\[b\]([\s\S]*?)\[\/b\]/gi, '<strong>$1</strong>')
      .replace(/\[i\]([\s\S]*?)\[\/i\]/gi, '<em>$1</em>')
      .replace(/\[u\]([\s\S]*?)\[\/u\]/gi, '<u>$1</u>')
      .replace(/\[s\]([\s\S]*?)\[\/s\]/gi, '<s>$1</s>')
      .replace(/\[center\]([\s\S]*?)\[\/center\]/gi, '<div class="bb-center">$1</div>')
      .replace(/\[left\]([\s\S]*?)\[\/left\]/gi, '<div class="bb-left">$1</div>')
      .replace(/\[right\]([\s\S]*?)\[\/right\]/gi, '<div class="bb-right">$1</div>')
      .replace(
        /\[quote(?:=([^\]]+))?\]([\s\S]*?)\[\/quote\]/gi,
        (_m, author: string | undefined, body: string) => {
          const cite = author ? `<div class="bb-quote-author">${author} wrote:</div>` : '';
          return `<blockquote class="bb-quote">${cite}${body.trim()}</blockquote>`;
        },
      )
      .replace(
        /\[spoiler\]([\s\S]*?)\[\/spoiler\]/gi,
        '<details class="bb-spoiler"><summary>Spoiler</summary><div>$1</div></details>',
      )
      .replace(/\[size=([1-7])\]([\s\S]*?)\[\/size\]/gi, (_m, size: string, body: string) => {
        const pxMap: Record<string, string> = {
          '1': '11px',
          '2': '12px',
          '3': '14px',
          '4': '16px',
          '5': '20px',
          '6': '24px',
          '7': '28px',
        };
        return `<span style="font-size:${pxMap[size] ?? '14px'}">${body}</span>`;
      })
      .replace(/\[color=([^\]]+)\]([\s\S]*?)\[\/color\]/gi, (_m, color: string, body: string) => {
        const safe = sanitizeColor(color);
        return safe ? `<span style="color:${safe}">${body}</span>` : body;
      })
      .replace(/\[font=([^\]]+)\]([\s\S]*?)\[\/font\]/gi, (_m, font: string, body: string) => {
        const safe = sanitizeFont(font);
        return safe ? `<span style="font-family:${safe}">${body}</span>` : body;
      });
  }

  // Lists (ordered `[list=1]` and unordered `[list]`, stripping closing `[/*]` tags)
  text = text.replace(
    /\[list(=1)?\]([\s\S]*?)\[\/list\]/gi,
    (_m, ordered: string | undefined, inner: string) => {
      const items = inner
        .replace(/\[\/\*\]/gi, '')
        .split(/\[\*\]/i)
        .map((part) => part.replace(/^\s+|\s+$/g, ''))
        .filter((part) => part.length > 0)
        .map((part) => `<li>${part}</li>`)
        .join('');
      const tag = ordered ? 'ol' : 'ul';
      return `<${tag} class="bb-list">${items}</${tag}>`;
    },
  );

  // URLs: [url=https://...]label[/url] and [url]https://...[/url]
  text = text.replace(/\[url=([^\]]+)\]([\s\S]*?)\[\/url\]/gi, (_m, href: string, label: string) => {
    const decoded = href.replaceAll('&amp;', '&').trim();
    if (!isSafeHttpUrl(decoded)) return label;
    return `<a href="${escapeHtml(decoded)}" target="_blank" rel="noopener noreferrer">${label}</a>`;
  });
  text = text.replace(/\[url\]([\s\S]*?)\[\/url\]/gi, (_m, href: string) => {
    const decoded = href.replaceAll('&amp;', '&').trim();
    if (!isSafeHttpUrl(decoded)) return escapeHtml(decoded);
    const safe = escapeHtml(decoded);
    return `<a href="${safe}" target="_blank" rel="noopener noreferrer">${safe}</a>`;
  });

  // Images: [img]https://...[/img], [img width=480,height=620]..., [img=480x620]...
  text = text.replace(/\[img([^\]]*)\]([\s\S]*?)\[\/img\]/gi, (_m, attrs: string, src: string) => {
    const decoded = src.replaceAll('&amp;', '&').trim();
    if (!isSafeHttpsUrl(decoded)) return '[blocked image URL]';
    const dims = parseImgDimensions(attrs);
    const wAttr = dims.width ? ` width="${dims.width}"` : '';
    const hAttr = dims.height ? ` height="${dims.height}"` : '';
    return `<img class="bb-img" src="${escapeHtml(decoded)}"${wAttr}${hAttr} alt="Mod image" loading="lazy" />`;
  });

  // YouTube tags -> safe external link
  text = text.replace(/\[youtube\]([a-zA-Z0-9_-]{6,20})\[\/youtube\]/gi, (_m, id: string) => {
    const url = `https://www.youtube.com/watch?v=${id}`;
    return `<a href="${url}" target="_blank" rel="noopener noreferrer">YouTube Video (${id})</a>`;
  });

  // Avoid extra `<br />` right after block elements
  text = text.replace(/(<\/(?:ul|ol|blockquote|h3|div)>|<hr class="bb-line" \/>)\r?\n/gi, '$1');

  // Line breaks
  text = text.replace(/\r?\n/g, '<br />');

  // Restore code blocks
  text = text.replace(/\u0000CODEBLOCK_(\d+)\u0000/g, (_m, idx: string) => {
    return codeBlocks[Number(idx)] ?? '';
  });

  return text;
}
