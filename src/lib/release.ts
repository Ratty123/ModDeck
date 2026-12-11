import type { ArchiveItem, ArchiveProbeResult, ReleaseResult, ReleaseRequest, TextBase } from './types/ipc';

export type Preset = Pick<
  ReleaseRequest,
  | 'name'
  | 'file_category'
  | 'description'
  | 'primary_mod_manager_download'
  | 'allow_mod_manager_download'
  | 'show_requirements_pop_up'
  | 'archive_existing_file'
  | 'update_mod_version'
>;
export interface Package extends Preset {
  id: string;
  path: string;
  target: string;
  probe: ArchiveProbeResult;
  items: ArchiveItem[];
  warning: string;
  previous: ArchiveItem[];
  result?: ReleaseResult;
  attempted?: boolean;
}
export interface Fix {
  id: string;
  title: string;
  reply: string;
  locked: boolean;
  private: boolean;
  fixed?: boolean;
  replied?: boolean;
  attempted?: boolean;
}
export interface PlannedText {
  before: TextBase;
  after: TextBase;
  done?: boolean;
  draftStamp?: string;
}
export interface ReleasePlan {
  id: string;
  modId: string;
  modName: string;
  version: string;
  files: Package[];
  fixes: Fix[];
  changelog: string;
  posted?: boolean;
  text?: PlannedText;
  completed?: boolean;
  lastError?: string;
}
export function nextVersion(current: string | null) {
  if (!current) return '1.0.0';
  const match = /^(.*?)(\d+)$/.exec(current);
  return match
    ? match[1] + (BigInt(match[2]) + 1n).toString().padStart(match[2].length, '0')
    : current + '.1';
}
export function newPlan(modId: string, modName: string, version: string | null): ReleasePlan {
  return {
    id: crypto.randomUUID(),
    modId,
    modName,
    version: nextVersion(version),
    files: [],
    fixes: [],
    changelog: '',
  };
}

export function preset(f: Preset): Preset {
  return {
    name: f.name,
    file_category: f.file_category,
    description: f.description,
    primary_mod_manager_download: f.primary_mod_manager_download,
    allow_mod_manager_download: f.allow_mod_manager_download,
    show_requirements_pop_up: f.show_requirements_pop_up,
    update_mod_version: f.update_mod_version,
    archive_existing_file: f.archive_existing_file,
  };
}
export function validatePlan(p: ReleasePlan, { requireFiles = true } = {}) {
  const warnings: string[] = [];
  if (requireFiles && !p.files.length) warnings.push('Add an archive.');
  if (!/^[a-zA-Z0-9.-]{1,50}$/.test(p.version))
    warnings.push('Use 1 to 50 letters, digits, dots or hyphens for the version.');
  if (p.files.filter((f) => f.primary_mod_manager_download).length > 1)
    warnings.push('Choose one primary download.');
  if (new TextEncoder().encode(p.changelog).length > 65535)
    warnings.push('The changelog exceeds 65,535 bytes.');
  if (p.fixes.some((f) => Array.from(f.reply).length > 5000 || (f.locked && f.reply.trim())))
    warnings.push('Remove replies to locked threads and keep each reply within 5,000 characters.');
  if (
    p.text &&
    ((!p.text.after.description.trim() && p.text.after.description !== p.text.before.description) ||
      (p.text.after.summary !== p.text.before.summary &&
        (!p.text.after.summary.trim() ||
          Array.from(p.text.after.summary.trim().replace(/\s+/g, ' ')).length > 350)))
  )
    warnings.push('Check the attached summary and description.');
  const hashes = new Set<string>(),
    targets = new Set<string>();
  for (const f of p.files) {
    if (!f.name.trim() || !/^[a-zA-Z0-9 _'().-]{1,50}$/.test(f.name))
      warnings.push(
        'Check the file name for ' +
          f.probe.filename +
          '. Use up to 50 letters, numbers, spaces or simple punctuation.',
      );
    if (new TextEncoder().encode(f.description ?? '').length > 255)
      warnings.push(f.name + ' description exceeds 255 bytes.');
    if (f.primary_mod_manager_download && (f.file_category !== 'main' || !f.allow_mod_manager_download))
      warnings.push('A primary download must be a main file with manager downloads enabled.');
    if (hashes.has(f.probe.md5_hex)) warnings.push('Duplicate archive in this plan: ' + f.probe.filename);
    hashes.add(f.probe.md5_hex);
    const key = f.target || 'new:' + f.name.toLowerCase();
    if (targets.has(key)) warnings.push('Multiple uploads target ' + f.name + '.');
    targets.add(key);
  }
  return warnings;
}

export function inspect(items: ArchiveItem[], previous: ArchiveItem[]) {
  const old = new Map(previous.map((f) => [f.path, f]));
  const added: string[] = [],
    changed: string[] = [],
    flagged: string[] = [];
  const roots = new Set(previous.map((f) => f.path.split('/')[0]));
  const extra = new Set<string>();
  for (const file of items) {
    const path = file.path;
    if (
      /(^|\/)(\.git|\.vs|\.idea|\.vscode|node_modules|__MACOSX|\.env(?:\.[^/]*)?|Thumbs\.db|\.DS_Store|\.\.)($|\/)|\.(bak|pdb|tmp|log|psd|blend|orig|suo|user)$/i.test(
        path,
      )
    )
      flagged.push(path);
    if (roots.size && path.includes('/') && !roots.has(path.split('/')[0])) extra.add(path.split('/')[0]);
    const before = old.get(path);
    if (!before) added.push(path);
    else if (
      (before.size !== null && file.size !== null && before.size !== file.size) ||
      (before.crc && file.crc && before.crc !== file.crc)
    )
      changed.push(path);
    old.delete(path);
  }
  return { added, changed, missing: [...old.keys()], flagged, extra: [...extra] };
}
export function formatSize(bytes: number) {
  return bytes < 1024
    ? bytes + ' B'
    : bytes < 1048576
      ? (bytes / 1024).toFixed(1) + ' KiB'
      : (bytes / 1048576).toFixed(2) + ' MiB';
}
export function fileKey(mid: string, f: Package) {
  return mid + '/' + (f.target || 'new:' + f.name);
}
export function outstanding(plan: ReleasePlan) {
  return [
    ...plan.files.filter((f) => !f.result).map((f) => f.name),
    ...(!plan.posted && plan.changelog.trim() ? ['Changelog'] : []),
    ...(plan.text && !plan.text.done ? ['Page text'] : []),
    ...plan.fixes.flatMap((f) => [
      ...(!f.fixed ? ['Fix #' + f.id] : []),
      ...(f.reply.trim() && !f.replied ? ['Reply #' + f.id] : []),
    ]),
  ];
}
