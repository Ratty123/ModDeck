import type { ModBug } from './types/ipc';

export interface BugFilter {
  mod: string;
  state: string;
  status: string;
  priority: string;
  unread: boolean;
  version: string;
  query: string;
  replies: boolean;
}
export function searchBugs(bugs: ModBug[], query: string, version: string) {
  const words = query.toLowerCase().trim().split(/\s+/);
  return bugs.filter((b) => {
    if (version && b.downloaded_version?.version !== version) return false;
    const body = [
      b.id,
      b.mod.name,
      b.title,
      b.description,
      b.reporter.name,
      b.reply_text,
      b.downloaded_version?.file_name,
    ]
      .join(' ')
      .toLowerCase();
    return words.every((w) => body.includes(w));
  });
}
function terms(title: string) {
  return new Set(
    title
      .toLowerCase()
      .match(/[\p{Letter}\p{Number}]{3,}/gu)
      ?.filter((w) => !['the', 'and', 'with', 'mod', 'from', 'for', 'when', 'that', 'this'].includes(w)),
  );
}
export function similarReports(current: ModBug, bugs: ModBug[]) {
  const title = terms(current.title);
  return bugs
    .filter((b) => b.mod.id === current.mod.id && b.id !== current.id)
    .map((b) => {
      const other = terms(b.title);
      const overlap = [...title].filter((t) => other.has(t)).length;
      const score =
        b.title.toLowerCase() === current.title.toLowerCase()
          ? 1
          : overlap / Math.max(1, title.size + other.size - overlap);
      return { bug: b, score };
    })
    .filter((row) => row.score >= 0.35)
    .sort((a, b) => b.score - a.score)
    .slice(0, 5)
    .map((r) => r.bug);
}
