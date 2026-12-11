import { api, parseUiError } from '../api/commands';
import { appStore } from './app.svelte';
import { record } from './workspace.svelte';
import { fileKey, preset, validatePlan, type ReleasePlan } from '../release';
import type { UploadProgressEvent } from '../types/ipc';

class Releases {
  running = $state(false);
  active = $state<ReleasePlan | null>(null);
  progress = $state<UploadProgressEvent | null>(null);
  stage = $state('');
  stopping = $state(false);
  clear() {
    this.active = null;
    this.progress = null;
    this.stage = '';
  }
  async stop() {
    this.stopping = true;
    try {
      await api.cancelUpload();
    } catch (e) {
      appStore.setError(e);
    }
  }
  check() {
    if (this.stopping) throw new Error('Stopped. Completed steps have been saved.');
  }
  async run(plan: ReleasePlan) {
    if (this.running) return;
    this.running = true;
    this.stopping = false;
    this.active = plan;
    this.progress = null;
    const save = () => record('releases', plan.id, plan);
    try {
      const problems = validatePlan(plan);
      if (problems.length) throw new Error(problems.join(' '));
      plan.lastError = '';
      await save();
      this.stage = 'Verifying release';
      const remaining = plan.files.filter((f) => !f.result);
      const targets = remaining.length ? await api.listModFiles(plan.modId) : [];
      if (plan.text && !plan.text.done && remaining.length) {
        const { before, after } = plan.text;
        const m = appStore.mods.find((m) => m.id === plan.modId);
        const live = await api.loadModText(plan.modId, m?.game_domain, m?.game_scoped_id);
        if (
          ![before, after].some(
            (t) =>
              t.summary === (live.remote_summary ?? '') && t.description === (live.remote_description ?? ''),
          )
        ) {
          throw new Error(
            'The attached page changed on Nexus. Resolve it in the editor and reload the page draft before publishing.',
          );
        }
      }
      for (const f of remaining) {
        this.check();
        // Verify every later archive before publishing the first. Rust also hashes
        // each file immediately before transfer.
        if (f !== remaining[0] && (await api.probeArchive(f.path)).md5_hex !== f.probe.md5_hex)
          throw new Error(f.name + ' changed since review. Remove it and select the new archive.');
        const target = targets.find((t) => t.id === f.target);
        if (f.target && !target) throw new Error('The target file is no longer available on this mod.');
        const files = target ? [target] : targets.filter((t) => t.name === f.name);
        for (const file of files) {
          if ((await api.fileVersions(file.id)).some((v) => v.version === plan.version)) {
            throw new Error(
              f.name + ' already lists this version on Nexus. Verify the file before continuing.',
            );
          }
        }
      }
      for (const f of plan.files) {
        if (f.result) continue;
        this.check();
        this.stage = 'Publishing ' + f.name;
        f.attempted = true;
        await save();
        this.check();
        f.result = await api.publishRelease({
          ...preset(f),
          archive_existing_file: !!f.target && f.archive_existing_file,
          existing_file_id: f.target || null,
          mod_id: plan.modId,
          mod_name: plan.modName,
          version: plan.version,
          file_path: f.path,
          step_id: f.id,
          expected_md5: f.probe.md5_hex,
          changelog_pending: !!plan.changelog.trim(),
        });
        this.progress = null;
        await save();
        await record('manifests', fileKey(plan.modId, f), f.items);
        if (!f.target) await record('manifests', plan.modId + '/' + f.result.created_id, f.items);
      }
      if (plan.changelog.trim() && !plan.posted) {
        this.check();
        this.stage = 'Posting changelog';
        await api.publishChangelog(
          plan.modId,
          plan.version,
          plan.changelog.trim(),
          plan.files.map((f) => f.result!.upload_id).filter(Boolean),
        );
        plan.posted = true;
        await save();
      }
      if (plan.text && !plan.text.done) {
        this.check();
        this.stage = 'Updating mod page';
        const { before, after, draftStamp } = plan.text;
        const m = appStore.mods.find((m) => m.id === plan.modId);
        const live = await api.loadModText(plan.modId, m?.game_domain, m?.game_scoped_id);
        if (
          (live.remote_summary ?? '') !== after.summary ||
          (live.remote_description ?? '') !== after.description
        ) {
          this.check();
          await api.publishModText(
            plan.modId,
            after.summary === before.summary ? null : after.summary,
            after.description === before.description ? null : after.description,
            before,
            'Release ' + plan.version,
            draftStamp,
          );
        }
        plan.text.done = true;
        await save();
      }
      for (const bug of plan.fixes) {
        if (bug.fixed && (bug.replied || !bug.reply.trim())) continue;
        this.check();
        this.stage = 'Checking bug #' + bug.id;
        const current = await api.getBugDetail(bug.id);
        if (current.mod.id !== plan.modId)
          throw new Error('Report #' + bug.id + ' belongs to a different mod.');
        if (!bug.fixed) {
          this.check();
          this.stage = 'Marking #' + bug.id + ' fixed';
          if (current.status !== 'fixed' || current.fixed_version !== plan.version)
            await api.updateBug({
              bugId: bug.id,
              modId: plan.modId,
              status: 'fixed',
              fixedVersion: plan.version,
            });
          bug.fixed = true;
          await save();
        }
        if (bug.reply.trim() && !bug.replied) {
          this.check();
          this.stage = 'Replying to #' + bug.id;
          if (current.is_locked)
            throw new Error('Report #' + bug.id + ' is locked. Remove its reply to continue.');
          const duplicate = current.replies.some(
            (r) =>
              r.content.trim() === bug.reply.trim() &&
              String(r.author.id) === String(appStore.auth.user?.user_id),
          );
          if (!duplicate) {
            bug.attempted = true;
            await save();
            this.check();
            await api.replyToBug(bug.id, plan.modId, bug.reply);
          }
          bug.replied = true;
          await save();
        }
      }
      plan.completed = true;
      await save();
      this.stage = 'Release completed';
      appStore.pushToast('success', plan.modName + ' v' + plan.version + ' published.');
      await appStore.syncNow();
    } catch (e) {
      plan.lastError = parseUiError(e).message;
      this.stage = 'Release paused';
      appStore.setError(e);
      try {
        await save();
      } catch {
        appStore.pushToast('error', 'Checkpoint save failed. Verify the completed steps on Nexus.');
      }
    } finally {
      this.running = false;
      this.progress = null;
      this.stopping = false;
    }
  }
}
export const releases = new Releases();
