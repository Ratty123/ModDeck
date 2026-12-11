<script lang="ts">
  import { workspace } from '../stores/workspace.svelte';
  import { appStore } from '../stores/app.svelte';
  let { modId, bugId, title = '' }: { modId: string; bugId?: string; title?: string } = $props();
  let text = $state(''),
    due = $state('');
  let tasks = $derived(
    Object.values(workspace.tasks)
      .filter((t) => t.modId === modId && (!bugId || t.bugId === bugId))
      .sort((a, b) => Number(a.done) - Number(b.done) || (a.due ?? Infinity) - (b.due ?? Infinity)),
  );
  async function add() {
    const body = text.trim() || title;
    if (!body) return;
    await workspace.saveTask({
      id: crypto.randomUUID(),
      modId,
      bugId,
      title: body,
      done: false,
      due: due ? new Date(due).getTime() : null,
    });
    text = '';
    due = '';
  }
</script>

<div class="stack">
  <form
    class="flow"
    onsubmit={(e) => {
      e.preventDefault();
      void add();
    }}
  >
    <input
      class="input grow task-name"
      aria-label="Task"
      placeholder={title || 'Task or planned feature'}
      bind:value={text}
    />
    <input class="input" aria-label="Optional reminder" type="datetime-local" bind:value={due} />
    <button class="btn" disabled={(!text.trim() && !title) || !modId}
      >{bugId ? 'Add follow-up' : 'Add task'}</button
    >
  </form>
  {#each tasks as t (t.id)}
    <div class="flow">
      <label class="toggle grow"
        ><input
          type="checkbox"
          checked={t.done}
          onchange={() => workspace.saveTask({ ...t, done: !t.done })}
        /><span style:text-decoration={t.done ? 'line-through' : ''}>{t.title}</span></label
      >
      {#if t.due}<span class:caution={!t.done && t.due <= appStore.clock} class="dim"
          >{new Date(t.due).toLocaleString()}</span
        >{/if}
      {#if t.bugId && !bugId}<button
          class="btn btn-xs"
          onclick={() => appStore.openBugsForMod(modId, t.bugId)}>#{t.bugId}</button
        >{/if}
      <button class="btn btn-xs" onclick={() => workspace.removeTask(t.id)}>Remove</button>
    </div>
  {/each}
</div>

<style>
  form .task-name {
    flex: 1 1 180px;
  }
  label span {
    overflow-wrap: anywhere;
  }
  form {
    container-type: inline-size;
  }
  @container (max-width:455px) {
    form .task-name {
      flex-basis: 100%;
    }
    input[type='datetime-local'] {
      flex: 1;
    }
  }
</style>
