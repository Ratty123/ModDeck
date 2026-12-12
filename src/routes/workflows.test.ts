import { afterEach, beforeEach, describe, it, expect, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { api } from '../lib/api/commands';
import { appStore } from '../lib/stores/app.svelte';
import { workspace, blankProject, flushRecords } from '../lib/stores/workspace.svelte';
import { releases } from '../lib/stores/releases.svelte';
import type { DashboardMod, ModBugWithReplies } from '../lib/types/ipc';
import Dashboard from './DashboardView.svelte';
import { dashboardKeys, loadShortcuts, defaultShortcuts } from '../lib/dashboard';
import Publish from './PublishView.svelte';
import Bugs from './BugsView.svelte';
import Editor from './EditorView.svelte';
import Projects from './ProjectsView.svelte';
import Activity from './ActivityView.svelte';

vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: async () => ['main.zip', 'patch.zip'],
  confirm: async () => true,
  save: async () => null,
}));

const mod = {
  id: 'a',
  name: 'Example',
  version: '1.0',
  game_domain: 'game',
  game_scoped_id: '22',
  status: 'published',
} as DashboardMod;
const thread = (id: string) =>
  ({
    id,
    mod: { id: 'a', name: 'Example', game: { domain_name: 'game' } },
    title: 'Report ' + id,
    description: 'Sample',
    status: 'new',
    priority: 'medium',
    reporter: { name: 'Pat' },
    replies: [],
    reply_count: 0,
    is_locked: false,
    is_private: false,
  }) as unknown as ModBugWithReplies;
beforeEach(() => {
  appStore.mods = [mod];
  appStore.selectedModId = 'a';
  appStore.bugTarget = null;
  appStore.clearError();
  releases.clear();
  workspace.ready = true;
  appStore.auth = {
    signed_in: true,
    user: { user_id: 1, name: 'Test', is_premium: false, is_supporter: false, profile_url: null },
  };
  workspace.projects = {};
  workspace.tasks = {};
  workspace.links = {};
  vi.spyOn(api, 'records').mockResolvedValue({});
  vi.spyOn(api, 'saveRecord').mockResolvedValue();
  vi.spyOn(api, 'listBugs').mockResolvedValue({
    bugs: [thread('1'), thread('2')],
    meta: { page: 1, page_size: 2, total_count: 2 },
  });
  vi.spyOn(api, 'getBugDetail').mockImplementation(async (id) => thread(id));
  vi.spyOn(api, 'listReplyTemplates').mockResolvedValue([]);
  vi.spyOn(appStore, 'refreshRateLimits').mockResolvedValue();
  vi.spyOn(appStore, 'refreshActivity').mockResolvedValue();
});
afterEach(async () => {
  cleanup();
  await tick();
  await flushRecords();
  vi.restoreAllMocks();
});
describe('offline desktop workflows', () => {
  it('syncs linked markdown to a local draft and preserves manual edits', async () => {
    workspace.projects.a = { ...blankProject(), readme: 'README.md' };
    workspace.links.a = {
      path: 'README.md',
      last: 'Previous',
      baseline: { summary: 'Example', description: 'Original' },
    };
    const read = vi.spyOn(api, 'readMarkdownFile').mockResolvedValue('**Update**');
    const live = {
      mod_id: 'a',
      name: 'Example',
      version: '1',
      remote_summary: 'Example',
      remote_description: 'Original',
      draft: null,
    };
    const load = vi.spyOn(api, 'loadModText').mockResolvedValue(live);
    const draft = {
      mod_id: 'a',
      summary: 'Example',
      description: '[b]Update[/b]',
      base_summary: 'Example',
      base_description: 'Original',
      updated_at: '2026-01-01',
    };
    const save = vi.spyOn(api, 'saveDraft').mockResolvedValue(draft);
    const publish = vi.spyOn(api, 'publishModText');
    await workspace.syncReadmes();
    expect(save).toHaveBeenCalledWith('a', 'Example', '[b]Update[/b]', {
      summary: 'Example',
      description: 'Original',
    });
    read.mockResolvedValue('**Another version**');
    load.mockResolvedValue({ ...live, draft: { ...draft, description: 'My manual change' } });
    await workspace.syncReadmes();
    expect(save).toHaveBeenCalledTimes(1);
    expect(publish).not.toHaveBeenCalled();
    expect(workspace.readmeStatus.a).toContain('preserved');
  });
  it('keeps unsent editor text with the original mod on an immediate switch', async () => {
    appStore.mods = [mod, { ...mod, id: 'b', name: 'Second' }];
    vi.spyOn(api, 'listReusableBlocks').mockResolvedValue([]);
    vi.spyOn(api, 'listPublishHistory').mockResolvedValue([]);
    vi.spyOn(api, 'loadModText').mockImplementation(async (id) => ({
      mod_id: id,
      name: id,
      version: '1',
      remote_summary: 'Summary ' + id,
      remote_description: 'Original ' + id,
      draft: null,
    }));
    const save = vi.spyOn(api, 'saveDraft').mockResolvedValue({
      mod_id: 'a',
      summary: 'Summary a',
      description: 'My edit',
      base_summary: 'Summary a',
      base_description: 'Original a',
      updated_at: '2026-01-01',
    });
    render(Editor);
    await fireEvent.input(await screen.findByPlaceholderText('Write BBCode here...'), {
      target: { value: 'My edit' },
    });
    const selector = screen.getByDisplayValue('Example (game)');
    await fireEvent.change(selector, { target: { value: 'b' } });
    await screen.findByDisplayValue('Original b');
    expect(save).toHaveBeenCalledWith('a', 'Summary a', 'My edit', {
      summary: 'Summary a',
      description: 'Original a',
    });
  });
  describe('dashboard', () => {
    beforeEach(() => {
      vi.stubGlobal(
        'ResizeObserver',
        class {
          observe() {}
          disconnect() {}
        },
      );
      appStore.mods = [mod, { ...mod, id: 'b', name: 'Another', game_scoped_id: '91' }].map((m) => ({
        ...m,
        downloads: 0,
        unique_downloads: 0,
        endorsements: 0,
        comment_count: 0,
        open_bug_count: 0,
        new_comment_count: m.id === 'a' ? 0 : 1,
        file_count: 0,
        game_name: 'Sample game',
      }));
    });
    afterEach(() => {
      localStorage.removeItem(dashboardKeys.shortcuts);
      localStorage.removeItem(dashboardKeys.columns);
      vi.unstubAllGlobals();
      appStore.route = 'dashboard';
      appStore.settings.hide_nexus_hidden_mods = false;
    });
    it('keeps the Columns picker on screen as the dashboard resizes and scrolls', async () => {
      vi.stubGlobal('innerHeight', 430);
      render(Dashboard);
      const trigger = screen.getByRole('button', { name: /^Columns/ });
      const anchor = vi.spyOn(trigger.parentElement!, 'getBoundingClientRect');
      anchor.mockReturnValue(new DOMRect(750, 260, 120, 32));
      await fireEvent.click(trigger);
      const menu = screen.getByRole('dialog', { name: 'Visible dashboard columns' });
      expect(menu.classList.contains('opens-up')).toBe(true);
      expect(parseFloat(menu.style.maxHeight)).toBeLessThan(260);
      await fireEvent.click(screen.getByText('Show All'));
      expect(trigger.textContent).toContain('9/9');

      vi.stubGlobal('innerHeight', 840);
      await fireEvent.resize(window);
      expect(menu.classList.contains('opens-up')).toBe(false);
      expect(parseFloat(menu.style.maxHeight)).toBeGreaterThan(500);
      await fireEvent.click(screen.getByText('Reset'));
      expect(trigger.textContent).toContain('8/9');

      anchor.mockReturnValue(new DOMRect(750, -50, 120, 32));
      await fireEvent.scroll(document);
      expect(trigger.getAttribute('aria-expanded')).toBe('false');
    });

    it('reveals actions for just the selected dashboard row', async () => {
      const open = vi.spyOn(appStore, 'openPublishForMod').mockImplementation(() => {});
      render(Dashboard);
      expect(screen.queryByText('Prepare release')).toBeNull();
      await fireEvent.click(screen.getByLabelText('Actions for Example'));
      await fireEvent.click(screen.getByLabelText('Actions for Another'));
      expect(screen.getByLabelText('Actions for Example').getAttribute('aria-expanded')).toBe('false');
      await fireEvent.click(screen.getByText('Prepare release'));
      expect(open).toHaveBeenCalledWith('b');
    });
    it('opens the clicked mod directly and remembers a different destination in cards and rows', async () => {
      const web = vi.spyOn(api, 'openModPage').mockResolvedValue();
      const editor = vi.spyOn(appStore, 'openEditorForMod').mockImplementation(() => {});
      const view = render(Dashboard);
      await fireEvent.click(screen.getByText('Another'));
      expect(web).toHaveBeenCalledWith('game', '91', 'page');
      await fireEvent.click(screen.getByText('Row buttons'));
      await fireEvent.change(screen.getByLabelText('Mod click action'), { target: { value: 'editor' } });
      await fireEvent.click(screen.getByText('Done'));
      await fireEvent.click(screen.getByText('Cards'));
      await fireEvent.click(screen.getByText('Example'));
      expect(editor).toHaveBeenLastCalledWith('a');
      view.unmount();
      render(Dashboard);
      await fireEvent.click(screen.getByText('Another'));
      expect(editor).toHaveBeenLastCalledWith('b');
      expect(web).toHaveBeenCalledTimes(1);
    });

    it('shares all, custom and menu-only shortcuts across cards and rows, including the hidden Actions column', async () => {
      localStorage.setItem(dashboardKeys.columns, JSON.stringify({ actions: false }));
      const open = vi.spyOn(appStore, 'openPublishForMod').mockImplementation(() => {});
      const view = render(Dashboard);
      expect(screen.queryByLabelText('Actions for Example')).toBeNull();
      await fireEvent.click(screen.getByText('Row buttons'));
      await fireEvent.click(screen.getByText('Show all'));
      expect(screen.queryByLabelText('Actions for Example')).toBeNull();
      expect(screen.getByLabelText('Move down for Example')).toBeTruthy();
      expect(screen.getByLabelText('Mark comments seen for Another')).toBeTruthy();
      expect(screen.queryByLabelText('Mark comments seen for Example')).toBeNull();
      await fireEvent.click(screen.getByText('Menu only'));
      expect(screen.queryByLabelText('Move down for Example')).toBeNull();
      expect(screen.getByLabelText('Actions for Example')).toBeTruthy();
      await fireEvent.click(screen.getByLabelText('Prepare release'));
      await fireEvent.click(screen.getByText('Done'));
      await fireEvent.click(screen.getByLabelText('Prepare release for Another'));
      expect(open).toHaveBeenCalledWith('b');
      expect(screen.queryByLabelText('Posts for Another')).toBeNull();
      view.unmount();
      render(Dashboard);
      await fireEvent.click(screen.getByText('Cards'));
      await fireEvent.click(screen.getByLabelText('Prepare release for Example'));
      expect(open).toHaveBeenLastCalledWith('a');
      await fireEvent.click(screen.getByLabelText('Actions for Example'));
      expect(screen.getByLabelText('Posts for Example')).toBeTruthy();
      expect(screen.getAllByLabelText('Prepare release for Example')).toHaveLength(1);
    });

    it('keeps a deliberately revealed hidden mod selected when opening Release Manager', async () => {
      vi.spyOn(api, 'listUploadHistory').mockResolvedValue([]);
      const files = vi.spyOn(api, 'listModFiles').mockResolvedValue([]);
      vi.spyOn(api, 'changelogs').mockResolvedValue([]);
      appStore.mods[1].status = 'hidden';
      appStore.settings.hide_nexus_hidden_mods = true;
      localStorage.setItem(dashboardKeys.shortcuts, JSON.stringify({ destination: 'release' }));
      const view = render(Dashboard);
      expect(screen.queryByText('Another')).toBeNull();
      await fireEvent.click(screen.getByLabelText('Show hidden'));
      await fireEvent.click(screen.getByText('Another'));
      expect(appStore.route).toBe('publish');
      view.unmount();
      render(Publish);
      await screen.findByLabelText('Changelog');
      expect(screen.getByDisplayValue('Another (game)')).toBe(screen.getByLabelText('Mod'));
      expect(files).toHaveBeenCalledWith('b');
      expect(appStore.activeMods.map((m) => m.id)).toEqual(['a']);
    });

    it('rejects invalid destinations and ignores duplicate or unsupported buttons from older backups', () => {
      localStorage.setItem(dashboardKeys.shortcuts, '{bad');
      expect(loadShortcuts()).toEqual(defaultShortcuts);
      localStorage.setItem(
        dashboardKeys.shortcuts,
        JSON.stringify({ destination: 'hide', buttons: ['pin', 'pin', 'other'] }),
      );
      expect(loadShortcuts()).toEqual({ destination: 'nexus', buttons: ['pin'] });
    });
  });
  it('keeps unsent release edits while browsing files, history and saved drafts', async () => {
    vi.spyOn(api, 'listUploadHistory').mockResolvedValue([]);
    vi.spyOn(api, 'listModFiles').mockResolvedValue([]);
    vi.spyOn(api, 'changelogs').mockResolvedValue([]);
    const publish = vi.spyOn(api, 'publishRelease');
    render(Publish);
    const review = await screen.findByRole<HTMLButtonElement>('button', { name: 'Review release' });
    expect(review.disabled).toBe(true);
    expect(screen.queryByText('Add an archive.')).toBeNull();
    await fireEvent.input(screen.getByLabelText('Changelog'), { target: { value: 'Notes for 1.2' } });
    await fireEvent.input(screen.getByLabelText('New version'), { target: { value: '1.2' } });
    await fireEvent.click(screen.getByRole('button', { name: /Nexus files/ }));
    expect(screen.queryByLabelText('Changelog')).toBeNull();
    await fireEvent.click(screen.getByText('Upload history'));
    expect(screen.getByText(/No uploads recorded/)).toBeTruthy();
    await fireEvent.click(screen.getByText('Prepare release'));
    expect(screen.getByDisplayValue('Notes for 1.2')).toBeTruthy();
    expect(screen.getByDisplayValue('1.2')).toBeTruthy();
    await fireEvent.click(screen.getByText('New draft'));
    const picker = await screen.findByLabelText<HTMLSelectElement>('Saved release drafts');
    expect(screen.getByDisplayValue('1.1')).toBeTruthy();
    await fireEvent.change(picker, { target: { value: picker.options[1].value } });
    expect(await screen.findByDisplayValue('Notes for 1.2')).toBeTruthy();
    expect(publish).not.toHaveBeenCalled();
  });
  it('reviews two files and selected fixes before writing', async () => {
    vi.spyOn(api, 'listUploadHistory').mockResolvedValue([]);
    vi.spyOn(api, 'listModFiles').mockResolvedValue([]);
    vi.spyOn(api, 'changelogs').mockResolvedValue([]);
    vi.spyOn(api, 'probeArchive').mockImplementation(async (path) => ({
      filename: path,
      md5_hex: path,
      uses_multipart: false,
      size_bytes: 100,
    }));
    vi.spyOn(api, 'inspectArchive').mockResolvedValue([{ path: 'data/example.ini', size: 5, crc: null }]);
    const publish = vi.spyOn(api, 'publishRelease');
    render(Publish);
    const add = await screen.findByText('Add archives');
    await waitFor(() => expect(add.closest('fieldset')?.disabled).toBe(false));
    await fireEvent.click(add);
    await screen.findByText('patch.zip · 100 B');
    await waitFor(() => expect(screen.getByText('Add archives').closest('fieldset')?.disabled).toBe(false));
    await fireEvent.click(screen.getByText('Fixes & replies'));
    await fireEvent.click(screen.getByLabelText(/#1 Report 1/));
    await fireEvent.click(screen.getByText('Append fixes'));
    await fireEvent.click(screen.getByText('Review release (4)'));
    expect(screen.getByRole('dialog').textContent).toContain('Mark #1 Report 1 fixed in 1.1');
    expect(screen.getByRole('dialog').textContent).toContain('patch.zip');
    await fireEvent.click(screen.getByText('Cancel'));
    expect(publish).not.toHaveBeenCalled();
  });
  it('keeps reply drafts separate while switching reports', async () => {
    render(Bugs);
    const first = await screen.findByText('Report 1');
    await fireEvent.click(first);
    const input = await screen.findByPlaceholderText('Write a public reply in BBCode...');
    await fireEvent.input(input, { target: { value: 'For report one' } });
    await fireEvent.click(screen.getByText('Report 2'));
    expect(
      (await screen.findByPlaceholderText<HTMLTextAreaElement>('Write a public reply in BBCode...')).value,
    ).toBe('');
    await fireEvent.click(screen.getByText('Report 1'));
    expect(
      (await screen.findByPlaceholderText<HTMLTextAreaElement>('Write a public reply in BBCode...')).value,
    ).toBe('For report one');
  });
  it('holds a changed page for three-way review and saves a resolution', async () => {
    vi.spyOn(api, 'listReusableBlocks').mockResolvedValue([]);
    vi.spyOn(api, 'listPublishHistory').mockResolvedValue([]);
    const draft = {
      mod_id: 'a',
      summary: 'Summary',
      description: 'Mine',
      base_summary: 'Summary',
      base_description: 'Original',
      updated_at: '2026-01-01',
    };
    vi.spyOn(api, 'loadModText').mockResolvedValue({
      mod_id: 'a',
      name: 'Example',
      version: '1',
      remote_description: 'Live',
      remote_summary: 'Summary',
      draft,
    });
    const save = vi.spyOn(api, 'saveDraft').mockResolvedValue(draft);
    render(Editor);
    await screen.findByText('Save resolution to draft');
    expect(screen.getByText('Live')).toBeTruthy();
    await fireEvent.click(screen.getByText('Save resolution to draft'));
    await waitFor(() =>
      expect(save).toHaveBeenCalledWith('a', 'Summary', 'Mine', { summary: 'Summary', description: 'Live' }),
    );
  });
  it('stores tasks locally for the active mod', async () => {
    render(Projects);
    await fireEvent.input(screen.getByLabelText('Task'), { target: { value: 'Check translation' } });
    await fireEvent.click(screen.getByText('Add task'));
    await flushRecords();
    expect(api.saveRecord).toHaveBeenCalledWith(
      'tasks',
      expect.any(String),
      expect.objectContaining({ modId: 'a', title: 'Check translation', done: false }),
    );
  });
  it('shows active events and dismisses a single item', async () => {
    appStore.activity = [
      {
        id: 7,
        mod_id: 'a',
        kind: 'comment',
        message: '3 new comments',
        created_at: '2026-01-01',
        bug_id: null,
        seen: false,
        dismissed: false,
        snoozed_until: 0,
        notified: false,
      },
    ];
    const update = vi.spyOn(api, 'updateActivity').mockResolvedValue();
    render(Activity);
    await fireEvent.click(screen.getByText('Dismiss'));
    expect(update).toHaveBeenCalledWith([7], 'dismiss', 0);
  });
});
