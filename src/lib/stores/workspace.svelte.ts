import { api } from '../api/commands';
import { appStore } from './app.svelte';
import { markdownToBbcode } from '../bbcode/converter';
import type { TextBase } from '../types/ipc';

export interface Project {
  folder: string;
  repository: string;
  build: string;
  readme: string;
  changelog: string;
  notes: string;
  variables: string;
}
export function blankProject(): Project {
  return { folder: '', repository: '', build: '', readme: '', changelog: '', notes: '', variables: '' };
}
export interface Task {
  id: string;
  modId: string;
  bugId?: string;
  title: string;
  done: boolean;
  due: number | null;
  fired?: boolean;
}
export interface ReadmeLink {
  path: string;
  last: string;
  baseline: TextBase;
}
export interface BugNotes {
  draft: string;
  notes: string;
  related: string[];
}

// Serialize saves to prevent a slow edit from overwriting a later one.
let tail = Promise.resolve();
export function record(kind: string, item: string, value: unknown) {
  const snapshot = JSON.parse(JSON.stringify(value));
  const saved = tail.then(() => api.saveRecord(kind, item, snapshot));
  tail = saved.catch((e) => appStore.setError(e));
  return saved;
}
export function flushRecords() {
  return tail;
}

class Workspace {
  projects = $state<Record<string, Project>>({});
  tasks = $state<Record<string, Task>>({});
  links = $state<Record<string, ReadmeLink>>({});
  readmeStatus = $state<Record<string, string>>({});
  ready = $state(false);
  error = $state('');
  editing = $state('');
  private scanning = false;
  async start() {
    this.ready = false;
    this.error = '';
    this.readmeStatus = {};
    const user = appStore.auth.user?.user_id;
    if (!user) return;
    try {
      const [projects, tasks, links] = await Promise.all([
        api.records<Project>('projects'),
        api.records<Task>('tasks'),
        api.records<ReadmeLink>('readmeTrust'),
      ]);
      if (user !== appStore.auth.user?.user_id) return;
      this.projects = projects;
      this.tasks = tasks;
      this.links = links;
      this.ready = true;
      void this.syncReadmes();
    } catch (e) {
      this.error = 'Could not load local projects.';
      appStore.setError(e);
    }
  }
  async syncReadmes() {
    if (!this.ready || this.scanning) return;
    this.scanning = true;
    const owner = appStore.auth.user?.user_id;
    try {
      for (const [id, link] of Object.entries(this.links)) {
        if (this.projects[id]?.readme !== link.path || !appStore.auth.signed_in) continue;
        try {
          const content = markdownToBbcode(await api.readMarkdownFile(link.path));
          if (content === link.last) continue;
          if (this.editing === id) {
            this.readmeStatus[id] = 'README changed. Import it in the editor or close the editor to sync.';
            continue;
          }
          const m = appStore.mods.find((m) => m.id === id);
          if (!m) continue;
          const text = await api.loadModText(id, m.game_domain, m.game_scoped_id);
          if (owner !== appStore.auth.user?.user_id || !this.ready || this.links[id]?.path !== link.path)
            continue;
          const draft = text.draft;
          if (
            this.editing === id ||
            !content.trim() ||
            (draft && draft.description !== link.last && draft.description !== content)
          ) {
            this.readmeStatus[id] = 'Local changes preserved. Review the README and draft in the editor.';
            continue;
          }
          const base = draft
            ? {
                summary: draft.base_summary ?? link.baseline.summary,
                description: draft.base_description ?? link.baseline.description,
              }
            : link.baseline;
          if (text.remote_description === link.last) base.description = link.last;
          const summary = draft?.summary ?? text.remote_summary ?? '';
          if (!draft) base.summary = summary;
          await api.saveDraft(id, summary, content, base);
          this.links[id] = { ...link, last: content, baseline: base };
          await record('readmeTrust', id, this.links[id]);
          this.readmeStatus[id] = 'README synchronized to the local draft.';
          appStore.pushToast('success', m.name + ' · README synchronized to draft.');
        } catch {
          this.readmeStatus[id] = 'README sync paused. Check the linked file and Nexus connection.';
        }
      }
    } finally {
      this.scanning = false;
    }
  }
  async saveTask(task: Task) {
    this.tasks[task.id] = task;
    await record('tasks', task.id, task);
  }
  async removeTask(id: string) {
    delete this.tasks[id];
    await record('tasks', id, null);
  }
}
export const workspace = new Workspace();
