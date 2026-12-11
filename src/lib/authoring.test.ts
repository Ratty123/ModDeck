import { beforeEach, describe, expect, it, vi, afterEach } from 'vitest';
import { expand, mergeField, mergeText, validatePage } from './bbcode/authoring';
import { aroundRelease, dailyGains, period, shift } from './performance';
import { inspect, nextVersion, newPlan, validatePlan, outstanding, type Package } from './release';
import { similarReports, searchBugs } from './bugs';
import type { StatSnapshot, ModBug } from './types/ipc';
import { api } from './api/commands';
import { appStore } from './stores/app.svelte';
import { releases } from './stores/releases.svelte';

beforeEach(() => {
  vi.spyOn(api, 'probeArchive').mockImplementation(async (path) => file(path).probe);
});
afterEach(() => {
  vi.restoreAllMocks();
  releases.clear();
  appStore.clearError();
});
describe('authoring merges', () => {
  it('combines disjoint edits including insertions and deletions', () => {
    expect(mergeField('a\nb\nc', 'A\nb\nc', 'a\nb\nC')).toBe('A\nb\nC');
    expect(mergeField('a\nb\nc', 'a\nc', 'a\nb\nc\nd')).toBe('a\nc\nd');
    expect(mergeField('a\nb', 'a\nlocal\nb', 'a\nremote\nb')).toBeNull();
  });
  it('does not silently replace overlapping changes', () => {
    const result = mergeText(
      { summary: 'a', description: 'base' },
      { summary: 'a', description: 'mine' },
      { summary: 'B', description: 'theirs' },
    );
    expect(result).toEqual({ merged: { summary: 'B', description: 'mine' }, overlap: true });
  });
  it('resolves variables for each target without recursive expansion', () => {
    expect(
      expand(
        '{{mod_name}} {{version}} {{link}} {{unknown}}',
        { name: 'App', version: '2' },
        'link=https://example.com/?a=b\nversion=1',
      ),
    ).toBe('App 2 https://example.com/?a=b {{unknown}}');
  });
  it('validates BBCode and ignores literal code', () => {
    const page = validatePage(
      '[b][i]Hello[/b][code][url]skip[/url][/code][url=bad]link[/url][img]https://example.com/x.png[/img]',
    );
    expect(page.warnings).toContain('Unexpected [/b]');
    expect(page.warnings).toContain('Malformed link · bad');
    expect(page.links).toEqual(['https://example.com/x.png']);
  });
});
const bug = (id: string, title: string, version: string): ModBug =>
  ({
    id,
    title,
    mod: { id: 'm', name: 'mod' },
    description: 'open report',
    reporter: { name: 'reporter' },
    reply_text: 'crash after reload',
    downloaded_version: { version },
  }) as ModBug;
it('searches report and reply bodies together and filters versions', () => {
  const a = bug('1', 'Texture missing after load', '1.0'),
    b = bug('2', 'Texture missing after install', '2.1');
  expect(searchBugs([a, b], 'report reload', '2.1')).toEqual([b]);
  expect(similarReports(a, [a, b, bug('3', 'Missing new dialogue', '2')])).toEqual([b]);
});
describe('analytics', () => {
  const rows = Array.from(
    { length: 15 },
    (_, i) =>
      ({
        snapshot_date: shift('2025-12-25', i),
        downloads: i <= 7 ? 10 * i : 70 + 20 * (i - 7),
        endorsements: i,
        comment_count: i,
      }) as StatSnapshot,
  );
  it('uses equal windows, includes release day and counts reports by creation date', () => {
    const { before, after } = aroundRelease(rows, ['2026-01-02', '2026-01-08'], '2026-01-02', 7, true);
    expect(before?.downloads).toBe(70);
    expect(after).toMatchObject({
      downloads: 140,
      previous: 70,
      growth: 100,
      endorsements: 7,
      bugs: 2,
      endorsementRate: 5,
    });
    expect(after?.bugRate).toBeCloseTo(14.286);
  });
  it('does not invent gains across gaps or zero-fill missing report data', () => {
    expect(dailyGains([rows[1], rows[3]])).toEqual([]);
    expect(period(rows, [], '2026-01-01', '2026-01-09', true)).toBeNull();
    expect(period(rows, [], '2026-01-02', '2026-01-08', false)?.bugs).toBeNull();
  });
});

function file(name: string): Package {
  return {
    id: name,
    path: name,
    probe: { filename: name, size_bytes: 10, md5_hex: name, uses_multipart: false },
    target: '',
    name,
    description: '',
    file_category: 'main',
    items: [],
    previous: [],
    warning: '',
    primary_mod_manager_download: false,
    allow_mod_manager_download: true,
    archive_existing_file: false,
    update_mod_version: true,
    show_requirements_pop_up: false,
  };
}
describe('release plans', () => {
  it('checks versions, duplicate content, changed and unexpected paths', () => {
    expect(nextVersion('1.09')).toBe('1.10');
    const p = newPlan('a', 'App', '1.0');
    p.files = [file('a'), file('a')];
    expect(validatePlan(p).join(' ')).toContain('Duplicate archive');
    const entry = (path: string, crc = 'abc') => ({ path, size: 1, crc });
    expect(inspect([entry('.git/config'), entry('mod/a', 'b')], [entry('mod/a'), entry('mod/b')])).toEqual({
      flagged: ['.git/config'],
      extra: ['.git'],
      missing: ['mod/b'],
      changed: ['mod/a'],
      added: ['.git/config'],
    });
  });
  it('retries only outstanding steps after a changelog failure', async () => {
    const p = newPlan('m', 'App', '2.0');
    p.files = [file('main'), file('patch')];
    p.changelog = 'fixes';
    p.fixes = [{ id: 'bug', title: 'report', private: false, locked: false, reply: 'Thanks' }];
    vi.spyOn(api, 'saveRecord').mockResolvedValue();
    vi.spyOn(api, 'listModFiles').mockResolvedValue([]);
    const upload = vi.spyOn(api, 'publishRelease').mockImplementation(async (f) => ({
      upload_id: f.name,
      created_id: f.name,
      changelog_posted: false,
      md5_hex: f.name,
    }));
    const post = vi
      .spyOn(api, 'publishChangelog')
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValue();
    vi.spyOn(api, 'getBugDetail').mockResolvedValue({ ...bug('bug', 'report', '1'), replies: [] });
    const update = vi.spyOn(api, 'updateBug').mockResolvedValue(bug('bug', 'report', '1'));
    const reply = vi
      .spyOn(api, 'replyToBug')
      .mockResolvedValue({ id: 'r', author: { id: '1', name: 'a' }, content: 'Thanks', created_at: '' });
    vi.spyOn(appStore, 'syncNow').mockResolvedValue();
    await releases.run(p);
    expect(upload).toHaveBeenCalledTimes(2);
    expect(outstanding(p)).toEqual(['Changelog', 'Fix #bug', 'Reply #bug']);
    expect(update).not.toHaveBeenCalled();
    await releases.run(p);
    expect(upload).toHaveBeenCalledTimes(2);
    expect(post).toHaveBeenCalledTimes(2);
    expect(update).toHaveBeenCalledTimes(1);
    expect(reply).toHaveBeenCalledTimes(1);
    expect(p.completed).toBe(true);
  });
  it('stops between uploads without losing the completed file', async () => {
    const p = newPlan('m', 'App', '2');
    p.files = [file('main'), file('patch')];
    vi.spyOn(api, 'saveRecord').mockResolvedValue();
    vi.spyOn(api, 'listModFiles').mockResolvedValue([]);
    vi.spyOn(api, 'cancelUpload').mockResolvedValue();
    vi.spyOn(api, 'publishRelease').mockImplementation(async (f) => {
      await releases.stop();
      return { upload_id: f.name, created_id: f.name, changelog_posted: false, md5_hex: f.name };
    });
    await releases.run(p);
    expect(outstanding(p)).toEqual(['patch']);
    expect(p.completed).toBeFalsy();
  });
});
