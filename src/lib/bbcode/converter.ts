import { decodeNexusEntities } from './parser';

export interface MarkdownToBbcodeOptions {
  headingStyle?: 'size' | 'heading';
  stripHtmlComments?: boolean;
}

/**
 * Counts Nexus `<br />` / `<br/>` / `<br>` tags outside `[code]...[/code]` blocks.
 */
export function countNexusBr(input: string): number {
  if (!input) return 0;
  const withoutCode = input.replace(/\[code\][\s\S]*?\[\/code\]/gi, '');
  const matches = withoutCode.match(/<br\s*\/?>/gi);
  return matches ? matches.length : 0;
}

/**
 * Counts Nexus `<br />` tags and encoded HTML entities (`&amp;`, `&#92;`, `&#39;`, `&quot;`, `&nbsp;`).
 */
export function countNexusMarkup(input: string): number {
  if (!input) return 0;
  const brs = countNexusBr(input);
  const entities = input.match(/&amp;|&#92;|&#0?39;|&quot;|&apos;|&nbsp;/gi);
  return brs + (entities ? entities.length : 0);
}

/**
 * Strips Nexus `<br />` line break artifacts into clean newlines while preserving
 * literal `<br />` inside `[code]...[/code]` blocks.
 */
export function cleanNexusBr(input: string): string {
  if (!input) return '';
  const codeBlocks: string[] = [];
  let text = input.replace(/\[code\][\s\S]*?\[\/code\]/gi, (match) => {
    const idx = codeBlocks.length;
    codeBlocks.push(match);
    return `\u0000CODE_${idx}\u0000`;
  });

  text = text
    .replace(/\r?\n[ \t]*<br\s*\/?>/gi, '\n')
    .replace(/<br\s*\/?>[ \t]*\r?\n/gi, '\n')
    .replace(/<br\s*\/?>/gi, '\n');

  return text.replace(/\u0000CODE_(\d+)\u0000/g, (_m, idx: string) => {
    return codeBlocks[Number(idx)] ?? '';
  });
}

/**
 * Cleans both Nexus `<br />` artifacts and Nexus-encoded HTML entities (`&amp;`, `&#92;`, `&#39;`, etc.).
 */
export function cleanNexusMarkup(input: string): string {
  if (!input) return '';
  const brCleaned = cleanNexusBr(input);
  return brCleaned
    .replace(/&nbsp;/gi, ' ')
    .replace(/&quot;/gi, '"')
    .replace(/&apos;|&#0?39;/gi, "'")
    .replace(/&#92;/g, '\\')
    .replace(/&amp;/gi, '&');
}

function convertInlineMarkdown(line: string): string {
  const inlineCode: string[] = [];
  let out = line.replace(/`([^`]+)`/g, (_m, code: string) => {
    const idx = inlineCode.length;
    inlineCode.push(`[font=Courier New]${code}[/font]`);
    return `\u0000ICODE_${idx}\u0000`;
  });

  // Images before links so `![alt](url)` is not matched as a link.
  out = out.replace(/!\[[^\]]*\]\((https?:\/\/[^)\s]+)\)/gi, '[img]$1[/img]');
  out = out.replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/gi, '[url=$2]$1[/url]');

  // Bold-italic, bold, italic, strikethrough, underline
  out = out.replace(/\*\*\*([^*\n]+)\*\*\*/g, '[b][i]$1[/i][/b]');
  out = out.replace(/\*\*([^*\n]+)\*\*/g, '[b]$1[/b]');
  out = out.replace(/__([^_\n]+)__/g, '[b]$1[/b]');
  out = out.replace(/~~([^~\n]+)~~/g, '[s]$1[/s]');
  out = out.replace(/<u>([\s\S]*?)<\/u>/gi, '[u]$1[/u]');
  out = out.replace(/(^|[^\w*])\*([^*\n]+)\*(?!\*)/g, '$1[i]$2[/i]');

  return out.replace(/\u0000ICODE_(\d+)\u0000/g, (_m, idx: string) => {
    return inlineCode[Number(idx)] ?? '';
  });
}

function splitTableRow(row: string): string[] {
  let trimmed = row.trim();
  if (trimmed.startsWith('|')) trimmed = trimmed.slice(1);
  if (trimmed.endsWith('|')) trimmed = trimmed.slice(0, -1);
  return trimmed.split('|').map((cell) => cell.trim());
}

function isTableSeparator(line: string): boolean {
  const cells = splitTableRow(line);
  return cells.length >= 1 && cells.every((c) => /^:?-{2,}:?$/.test(c));
}

function formatTableAsBbcode(headers: string[], rows: string[][]): string {
  const items = rows.map((row) => {
    const parts = headers
      .map((h, idx) => {
        const val = convertInlineMarkdown(row[idx] ?? '');
        if (!val && !h) return '';
        const hText = convertInlineMarkdown(h);
        return hText ? `[b]${hText}:[/b] ${val}` : val;
      })
      .filter(Boolean);
    return `[*]${parts.join(' | ')}`;
  });
  return `[list]\n${items.join('\n')}\n[/list]`;
}

/**
 * Converts Markdown (including GitHub alerts, `<details>` spoilers, tables, fenced code,
 * headings, lists, links, images) into Nexus Mods BBCode.
 */
export function markdownToBbcode(
  md: string,
  options: MarkdownToBbcodeOptions = {},
): string {
  if (!md) return '';
  const headingStyle = options.headingStyle ?? 'size';
  const stripHtmlComments = options.stripHtmlComments ?? true;

  // Preserve fenced code blocks before stripping HTML comments or converting `<details>`.
  const rawCodeBlocks: string[] = [];
  let preprocessed = md.replace(/\r\n/g, '\n').replace(
    /```[^\n]*\n([\s\S]*?)```/g,
    (_m, code: string) => {
      const idx = rawCodeBlocks.length;
      const body = code.replace(/\n$/, '');
      rawCodeBlocks.push(`[code]\n${body}\n[/code]`);
      return `\u0000RAWCODE_${idx}\u0000`;
    },
  );

  if (stripHtmlComments) {
    preprocessed = preprocessed.replace(/<!--[\s\S]*?-->/g, '');
  }

  // Convert `<details><summary>Title</summary>body</details>` into `[spoiler]...[/spoiler]`
  preprocessed = preprocessed.replace(
    /<details>\s*(?:<summary>([\s\S]*?)<\/summary>)?\s*([\s\S]*?)\s*<\/details>/gi,
    (_m, summary: string | undefined, body: string) => {
      const inner = markdownToBbcode(body.trim(), { headingStyle, stripHtmlComments: false });
      const titleLine = summary?.trim() ? `[b]${convertInlineMarkdown(summary.trim())}[/b]\n` : '';
      return `[spoiler]\n${titleLine}${inner}\n[/spoiler]`;
    },
  );

  const lines = preprocessed.split('\n');
  const out: string[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Restored raw code block token
    if (/^\s*\u0000RAWCODE_\d+\u0000\s*$/.test(line)) {
      out.push(line.trim());
      i++;
      continue;
    }

    // Horizontal rule
    if (/^\s*(?:---+|___+|\*\*\*+)\s*$/.test(line)) {
      out.push('[line]');
      i++;
      continue;
    }

    // Markdown pipe table (header + `| --- |` separator + rows)
    if (
      line.includes('|') &&
      i + 1 < lines.length &&
      lines[i + 1].includes('|') &&
      isTableSeparator(lines[i + 1])
    ) {
      const headers = splitTableRow(line);
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim().includes('|') && !/^\s*$/.test(lines[i])) {
        rows.push(splitTableRow(lines[i]));
        i++;
      }
      out.push(formatTableAsBbcode(headers, rows));
      continue;
    }

    // Headings
    const headingMatch = line.match(/^\s*(#{1,4})\s+(.+?)\s*$/);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const body = convertInlineMarkdown(headingMatch[2]);
      if (headingStyle === 'heading' && level <= 2) {
        out.push(`[heading]${body}[/heading]`);
      } else {
        const size = level === 1 ? 5 : level === 2 ? 4 : 3;
        out.push(`[size=${size}][b]${body}[/b][/size]`);
      }
      i++;
      continue;
    }

    // Blockquote (including GitHub `[!NOTE]` / `[!WARNING]` callouts)
    if (/^\s*>\s?/.test(line)) {
      const quoteLines: string[] = [];
      while (i < lines.length && /^\s*>\s?/.test(lines[i])) {
        const rawQuote = lines[i].replace(/^\s*>\s?/, '');
        const alertMatch = rawQuote.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*$/i);
        if (alertMatch) {
          const label = alertMatch[1].charAt(0).toUpperCase() + alertMatch[1].slice(1).toLowerCase();
          quoteLines.push(`[b]${label}:[/b]`);
        } else {
          quoteLines.push(convertInlineMarkdown(rawQuote));
        }
        i++;
      }
      out.push(`[quote]\n${quoteLines.join('\n')}\n[/quote]`);
      continue;
    }

    // Unordered list (including task list `- [x] ` / `- [ ] `)
    if (/^\s*[-*]\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i])) {
        let itemText = lines[i].replace(/^\s*[-*]\s+/, '');
        itemText = itemText.replace(/^\[([ xX])\]\s+/, (_m, mark: string) =>
          mark.toLowerCase() === 'x' ? '[b][Done][/b] ' : '[ ] ',
        );
        items.push(`[*]${convertInlineMarkdown(itemText)}`);
        i++;
      }
      out.push(`[list]\n${items.join('\n')}\n[/list]`);
      continue;
    }

    // Ordered list
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        items.push(`[*]${convertInlineMarkdown(lines[i].replace(/^\s*\d+\.\s+/, ''))}`);
        i++;
      }
      out.push(`[list=1]\n${items.join('\n')}\n[/list]`);
      continue;
    }

    out.push(convertInlineMarkdown(line));
    i++;
  }

  return out
    .join('\n')
    .replace(/\u0000RAWCODE_(\d+)\u0000/g, (_m, idx: string) => rawCodeBlocks[Number(idx)] ?? '');
}

/**
 * Converts common Nexus BBCode back into clean Markdown so authors can edit
 * existing mod descriptions quickly using Markdown syntax.
 */
export function bbcodeToMarkdown(bb: string): string {
  if (!bb) return '';
  let text = decodeNexusEntities(cleanNexusBr(bb)).replace(/\r\n/g, '\n');

  const codeBlocks: string[] = [];
  text = text.replace(/\[code\]([\s\S]*?)\[\/code\]/gi, (_m, inner: string) => {
    const idx = codeBlocks.length;
    const trimmed = inner.replace(/^\n+|\n+$/g, '');
    codeBlocks.push(`\`\`\`\n${trimmed}\n\`\`\``);
    return `\u0000MDCODE_${idx}\u0000`;
  });

  text = text.replace(/\[line\]/gi, '\n---\n');
  text = text.replace(/\[heading\]([\s\S]*?)\[\/heading\]/gi, '## $1');
  text = text.replace(/\[b\]\[size=[56]\]([\s\S]*?)\[\/size\]\[\/b\]/gi, '# $1');
  text = text.replace(/\[size=[56]\]\[b\]([\s\S]*?)\[\/b\]\[\/size\]/gi, '# $1');
  text = text.replace(/\[b\]\[size=4\]([\s\S]*?)\[\/size\]\[\/b\]/gi, '## $1');
  text = text.replace(/\[size=4\]\[b\]([\s\S]*?)\[\/b\]\[\/size\]/gi, '## $1');
  text = text.replace(/\[size=[1-7]\]([\s\S]*?)\[\/size\]/gi, '$1');

  text = text.replace(/\[list=1\]([\s\S]*?)\[\/list\]/gi, (_m, inner: string) => {
    const items = inner
      .replace(/\[\/\*\]/gi, '')
      .split(/\[\*\]/i)
      .map((s) => s.trim())
      .filter(Boolean)
      .map((s, idx) => `${idx + 1}. ${s}`);
    return items.join('\n');
  });

  text = text.replace(/\[list\]([\s\S]*?)\[\/list\]/gi, (_m, inner: string) => {
    const items = inner
      .replace(/\[\/\*\]/gi, '')
      .split(/\[\*\]/i)
      .map((s) => s.trim())
      .filter(Boolean)
      .map((s) => `- ${s}`);
    return items.join('\n');
  });

  text = text.replace(/\[quote(?:=[^\]]+)?\]([\s\S]*?)\[\/quote\]/gi, (_m, inner: string) => {
    return inner
      .trim()
      .split('\n')
      .map((l) => `> ${l}`)
      .join('\n');
  });

  text = text.replace(/\[img[^\]]*\]([\s\S]*?)\[\/img\]/gi, (_m, url: string) => `![](${url.trim()})`);
  text = text.replace(/\[url=([^\]]+)\]([\s\S]*?)\[\/url\]/gi, '[$2]($1)');
  text = text.replace(/\[url\]([\s\S]*?)\[\/url\]/gi, '[$1]($1)');

  text = text.replace(/\[b\]([\s\S]*?)\[\/b\]/gi, '**$1**');
  text = text.replace(/\[i\]([\s\S]*?)\[\/i\]/gi, '*$1*');
  text = text.replace(/\[s\]([\s\S]*?)\[\/s\]/gi, '~~$1~~');
  text = text.replace(/\[u\]([\s\S]*?)\[\/u\]/gi, '<u>$1</u>');
  text = text.replace(/\[font=[^\]]+\]([\s\S]*?)\[\/font\]/gi, '$1');
  text = text.replace(/\[color=[^\]]+\]([\s\S]*?)\[\/color\]/gi, '$1');

  return text.replace(/\u0000MDCODE_(\d+)\u0000/g, (_m, idx: string) => {
    return codeBlocks[Number(idx)] ?? '';
  });
}
