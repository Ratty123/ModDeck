import type { TextBase } from '../types/ipc';
import { computeLineDiff } from './diff';

export function expand(text: string, mod: { name: string; version: string | null }, variables = '') {
  const values = new Map<string, string>();
  for (const line of variables.split(/\r?\n/)) {
    const pos = line.indexOf('=');
    if (pos > 0) values.set(line.slice(0, pos).trim(), line.slice(pos + 1).trim());
  }
  values.set('mod_name', mod.name);
  if (mod.version) values.set('version', mod.version);
  return text.replace(/\{\{([\w-]+)\}\}/g, (token, key) => values.get(key) ?? token);
}
export function validatePage(text: string) {
  const warnings: string[] = [],
    stack: string[] = [],
    links = new Set<string>();
  const body = text.replace(/\[code\][\s\S]*?\[\/code\]/gi, '');
  for (const m of body.matchAll(
    /\[(\/?)(b|i|u|s|url|img|code|spoiler|list|quote|heading|center|left|right|font|size|color)(?:[= ][^\]]*)?\]/gi,
  )) {
    const tag = m[2].toLowerCase();
    if (!m[1]) stack.push(tag);
    else if (stack.at(-1) === tag) stack.pop();
    else warnings.push('Unexpected [/' + tag + ']');
  }
  for (const tag of stack) warnings.push('Unclosed [' + tag + ']');
  for (const m of body.matchAll(/\[(?:url(?:=([^\]]+))?|img[^\]]*)\]([^\[]*)/gi)) {
    const raw = (m[1] ?? m[2])
      .trim()
      .replace(/^['"]|['"]$/g, '')
      .replace(/&amp;/g, '&');
    try {
      const link = new URL(raw);
      if (!['http:', 'https:'].includes(link.protocol) || link.username || link.password) throw Error();
      links.add(link.toString());
    } catch {
      warnings.push('Malformed link · ' + (raw || '(blank)'));
    }
  }
  return { warnings: [...new Set(warnings)], links: [...links] };
}

interface Edit {
  start: number;
  end: number;
  insert: string[];
}
function edits(original: string, next: string) {
  const changes: Edit[] = [];
  let cursor = 0,
    edit: Edit | null = null;
  for (const line of computeLineDiff(original, next)) {
    if (line.kind === 'unchanged') {
      edit = null;
      cursor++;
      continue;
    }
    if (!edit) {
      edit = { start: cursor, end: cursor, insert: [] };
      changes.push(edit);
    }
    if (line.kind === 'removed') edit.end = ++cursor;
    else edit.insert.push(line.text);
  }
  return changes;
}
export function mergeField(original: string, local: string, live: string): string | null {
  if (local === live || live === original) return local;
  if (local === original) return live;
  const all = edits(original, local);
  for (const remote of edits(original, live)) {
    if (
      all.some(
        (f) =>
          f.start === remote.start &&
          f.end === remote.end &&
          f.insert.join('\n') === remote.insert.join('\n') &&
          f.insert.length === remote.insert.length,
      )
    )
      continue;
    if (all.some((f) => f.start === remote.start || (f.start < remote.end && remote.start < f.end)))
      return null;
    all.push(remote);
  }
  const result = original.replace(/\r\n/g, '\n').split('\n');
  for (const f of all.sort((a, b) => b.start - a.start)) result.splice(f.start, f.end - f.start, ...f.insert);
  return result.join('\n');
}
export function mergeText(base: TextBase, draft: TextBase, live: TextBase) {
  const summary = mergeField(base.summary, draft.summary, live.summary);
  const description = mergeField(base.description, draft.description, live.description);
  return {
    merged: { summary: summary ?? draft.summary, description: description ?? draft.description },
    overlap: summary === null || description === null,
  };
}
