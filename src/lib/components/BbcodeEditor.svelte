<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount } from 'svelte';
  import { api, parseUiError } from '../api/commands';
  import {
    bbcodeToMarkdown,
    cleanNexusMarkup,
    countNexusMarkup,
    markdownToBbcode,
  } from '../bbcode/converter';
  import { renderBbcode } from '../bbcode/parser';

  interface Props {
    value: string;
    placeholder?: string;
    rows?: number;
    maxLength?: number;
    fillHeight?: boolean;
    onchange: (next: string) => void;
  }

  let {
    value,
    placeholder = 'Write BBCode here...',
    rows = 12,
    maxLength,
    fillHeight = false,
    onchange,
  }: Props = $props();

  let mode = $state<'split' | 'edit' | 'preview' | 'markdown'>('split');
  let mdSource = $state('');
  let loadedMdPath = $state<string | null>(null);
  let loadedMdName = $state<string | null>(null);
  let headingStyle = $state<'size' | 'heading'>('size');
  let mdPreviewTab = $state<'bbcode' | 'rendered'>('rendered');
  let mdStatus = $state('');
  let copyNotice = $state('');
  let dragOver = $state(false);
  let textareaEl: HTMLTextAreaElement | undefined = $state();

  let rendered = $derived(renderBbcode(value));
  let cleanupCount = $derived(countNexusMarkup(value));
  let convertedBbcode = $derived(markdownToBbcode(mdSource, { headingStyle }));
  let convertedRendered = $derived(renderBbcode(convertedBbcode));

  function wrapSelection(openTag: string, closeTag: string, fallback = 'text') {
    if (!textareaEl) {
      onchange(`${value}${openTag}${fallback}${closeTag}`);
      return;
    }
    const start = textareaEl.selectionStart;
    const end = textareaEl.selectionEnd;
    const selected = value.slice(start, end) || fallback;
    const next = value.slice(0, start) + openTag + selected + closeTag + value.slice(end);
    onchange(next);
  }

  function insertSnippet(snippet: string) {
    if (!textareaEl) {
      onchange(`${value}${snippet}`);
      return;
    }
    const start = textareaEl.selectionStart;
    const end = textareaEl.selectionEnd;
    const next = value.slice(0, start) + snippet + value.slice(end);
    onchange(next);
  }

  const insertActions = {
    Image: () => wrapSelection('[img]', '[/img]', 'https://'),
    'Bullet list': () => insertSnippet('[list]\n[*]Item 1\n[*]Item 2\n[/list]'),
    Quote: () => wrapSelection('[quote]', '[/quote]'),
    Code: () => wrapSelection('[code]\n', '\n[/code]'),
    Spoiler: () => wrapSelection('[spoiler]', '[/spoiler]'),
    Divider: () => insertSnippet('\n[line]\n'),
  };

  function handleKeydown(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey)) return;
    const key = e.key.toLowerCase();
    if (key === 'b') {
      e.preventDefault();
      wrapSelection('[b]', '[/b]');
    } else if (key === 'i') {
      e.preventDefault();
      wrapSelection('[i]', '[/i]');
    } else if (key === 'u') {
      e.preventDefault();
      wrapSelection('[u]', '[/u]');
    } else if (key === 'k') {
      e.preventDefault();
      wrapSelection('[url=https://]', '[/url]', 'link text');
    }
  }

  function handleCleanMarkup() {
    onchange(cleanNexusMarkup(value));
  }

  async function copyBbcode(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copyNotice = 'Copied';
      setTimeout(() => (copyNotice = ''), 1800);
    } catch {
      copyNotice = 'Copy failed';
    }
  }

  function enterMarkdownMode() {
    if (!mdSource.trim() && value.trim()) {
      mdSource = bbcodeToMarkdown(value);
    }
    mode = 'markdown';
  }

  async function loadMdFromPath(path: string) {
    try {
      const content = await api.readMarkdownFile(path);
      mdSource = content;
      loadedMdPath = path;
      loadedMdName = path.split(/[/\\]/).pop() ?? path;
      mdStatus = 'Loaded';
      mode = 'markdown';
    } catch (e) {
      mdStatus = parseUiError(e).message;
    }
  }

  async function pickMarkdownFile() {
    const picked = await open({
      multiple: false,
      filters: [{ name: 'Markdown / Text', extensions: ['md', 'markdown', 'txt'] }],
    });
    if (typeof picked === 'string') {
      await loadMdFromPath(picked);
    }
  }

  async function reloadMarkdownFile() {
    if (!loadedMdPath) return;
    await loadMdFromPath(loadedMdPath);
  }

  async function saveConvertedBbcode() {
    if (!convertedBbcode.trim()) return;
    const defaultName = loadedMdName
      ? `${loadedMdName.replace(/\.[^.]+$/, '')}.bbcode.txt`
      : 'description.bbcode.txt';
    const outPath = await save({
      defaultPath: defaultName,
      filters: [{ name: 'BBCode / Text', extensions: ['txt', 'bbcode'] }],
    });
    if (typeof outPath === 'string') {
      try {
        await api.saveTextFile(outPath, convertedBbcode);
        mdStatus = `Saved ${outPath.split(/[/\\]/).pop() ?? outPath}`;
      } catch (e) {
        mdStatus = parseUiError(e).message;
      }
    }
  }

  onMount(() => {
    let unlistenDrop: (() => void) | null = null;
    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (mode !== 'markdown') return;
          if (event.payload.type === 'over') {
            dragOver = true;
          } else if (event.payload.type === 'leave') {
            dragOver = false;
          } else if (event.payload.type === 'drop') {
            dragOver = false;
            const first = event.payload.paths[0];
            if (first && /\.(md|markdown|txt)$/i.test(first)) {
              void loadMdFromPath(first);
            }
          }
        })
        .then((fn) => {
          unlistenDrop = fn;
        });
    } catch {
      // Ignored in non-Tauri Vitest environment
    }

    return () => {
      unlistenDrop?.();
    };
  });
</script>

<div class="bb-editor" class:fill-height={fillHeight}>
  <div class="bb-toolbar">
    <div class="bb-buttons">
      {#if mode === 'edit' || mode === 'split'}
        <div class="type-tools">
          <button type="button" title="Bold (Ctrl+B)" onclick={() => wrapSelection('[b]', '[/b]')}
            ><b>B</b></button
          >
          <button type="button" title="Italic (Ctrl+I)" onclick={() => wrapSelection('[i]', '[/i]')}
            ><i>I</i></button
          >
          <button type="button" title="Underline (Ctrl+U)" onclick={() => wrapSelection('[u]', '[/u]')}
            ><u>U</u></button
          >
          <button type="button" title="Strikethrough" onclick={() => wrapSelection('[s]', '[/s]')}
            ><s>S</s></button
          >
          <button type="button" title="Heading" onclick={() => wrapSelection('[size=4][b]', '[/b][/size]')}
            >H2</button
          >
        </div>
        <select
          class="bb-select size"
          title="Font size"
          onchange={(e) => {
            const sz = (e.currentTarget as HTMLSelectElement).value;
            if (sz) wrapSelection(`[size=${sz}]`, '[/size]');
            (e.currentTarget as HTMLSelectElement).value = '';
          }}
        >
          <option value="">Size</option>
          <option value="2">2 (Small)</option>
          <option value="3">3 (Normal)</option>
          <option value="4">4 (Subhead)</option>
          <option value="5">5 (Heading)</option>
          <option value="6">6 (Large)</option>
        </select>
        <select
          class="bb-select"
          title="Text color"
          onchange={(e) => {
            const c = (e.currentTarget as HTMLSelectElement).value;
            if (c) wrapSelection(`[color=${c}]`, '[/color]');
            (e.currentTarget as HTMLSelectElement).value = '';
          }}
        >
          <option value="">Color</option>
          <option value="#60a5fa">Blue</option>
          <option value="#4ade80">Green</option>
          <option value="#facc15">Yellow</option>
          <option value="#f87171">Red</option>
          <option value="#fb923c">Orange</option>
        </select>
        <button
          type="button"
          title="Link (Ctrl+K)"
          onclick={() => wrapSelection('[url=https://]', '[/url]', 'link')}>Link</button
        >
        <select
          class="bb-select insert"
          title="Insert BBCode"
          onchange={(e) => {
            const action = e.currentTarget.value as keyof typeof insertActions;
            if (action) insertActions[action]();
            e.currentTarget.value = '';
          }}
        >
          <option value="">Insert</option>
          {#each Object.keys(insertActions) as action}
            <option value={action}>{action}</option>
          {/each}
        </select>
      {:else if mode === 'markdown'}
        <button type="button" onclick={pickMarkdownFile}>Open .md</button>
        {#if loadedMdPath}
          <button type="button" title={`Reload ${loadedMdName} from disk`} onclick={reloadMarkdownFile}>
            Reload
          </button>
        {/if}
        <button
          type="button"
          title="Replace the Markdown source with the editor's BBCode converted to Markdown"
          onclick={() => (mdSource = bbcodeToMarkdown(value))}
        >
          Import BBCode
        </button>
        <button
          type="button"
          class="apply-btn"
          disabled={!convertedBbcode}
          onclick={() => {
            onchange(convertedBbcode);
            mode = 'split';
          }}
        >
          Replace editor
        </button>
        <button
          type="button"
          disabled={!convertedBbcode}
          onclick={() => {
            onchange(value ? `${value}\n\n${convertedBbcode}` : convertedBbcode);
            mode = 'split';
          }}
        >
          Append
        </button>
        <button
          type="button"
          title="Save converted BBCode to a file"
          disabled={!convertedBbcode}
          onclick={saveConvertedBbcode}>Export</button
        >
      {/if}

      {#if cleanupCount > 0}
        <button
          type="button"
          class="clean-btn"
          title="Strip legacy Nexus <br /> tags and encoded HTML entities"
          onclick={handleCleanMarkup}
        >
          Clean HTML ({cleanupCount})
        </button>
      {/if}
      <button
        type="button"
        title="Copy BBCode to clipboard"
        onclick={() => copyBbcode(mode === 'markdown' ? convertedBbcode : value)}
      >
        {copyNotice || 'Copy'}
      </button>
    </div>

    <div class="bb-modes">
      <button type="button" aria-pressed={mode === 'edit'} onclick={() => (mode = 'edit')}>Edit</button>
      <button type="button" aria-pressed={mode === 'split'} onclick={() => (mode = 'split')}>Split</button>
      <button type="button" aria-pressed={mode === 'preview'} onclick={() => (mode = 'preview')}
        >Preview</button
      >
      <button
        type="button"
        title="Convert Markdown to BBCode"
        aria-pressed={mode === 'markdown'}
        onclick={enterMarkdownMode}>Markdown</button
      >
    </div>
  </div>

  {#if mode === 'markdown'}
    <div class="bb-panes mode-split">
      <div class="md-left" class:drag-over={dragOver}>
        <div class="md-subbar">
          <span class="filename" title={loadedMdName ?? undefined}>
            {loadedMdName ?? 'Markdown source'}
          </span>
          {#if mdStatus}
            <span role="status" class="md-status" title={mdStatus}>{mdStatus}</span>
          {/if}
        </div>
        <textarea
          {rows}
          aria-label="Markdown source"
          bind:value={mdSource}
          placeholder="# Paste or drop a .md file here&#10;- Headings, tables, > [!NOTE] alerts, <details>, **bold**, *italic*, [links](https://...), ![images](https://...)&#10;- Converts straight to Nexus BBCode"
        ></textarea>
      </div>
      <div class="md-right">
        <div class="md-subbar">
          <label class="md-opts">
            Heading
            <select class="bb-select" bind:value={headingStyle}>
              <option value="size">[size][b]</option>
              <option value="heading">[heading]</option>
            </select>
          </label>
          <div class="bb-modes">
            <button
              type="button"
              aria-pressed={mdPreviewTab === 'rendered'}
              onclick={() => (mdPreviewTab = 'rendered')}
            >
              Preview
            </button>
            <button
              type="button"
              aria-pressed={mdPreviewTab === 'bbcode'}
              onclick={() => (mdPreviewTab = 'bbcode')}
            >
              BBCode
            </button>
          </div>
        </div>
        {#if mdPreviewTab === 'bbcode'}
          <pre class="md-bbcode">{convertedBbcode || 'Generated BBCode appears here.'}</pre>
        {:else}
          <div class="bb-preview md-prev">
            {#if !convertedBbcode.trim()}
              <span class="empty-preview">Rendered preview appears here.</span>
            {:else}
              {@html convertedRendered}
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="bb-panes mode-{mode}">
      {#if mode !== 'preview'}
        <textarea
          bind:this={textareaEl}
          {rows}
          {placeholder}
          aria-label="BBCode"
          maxlength={maxLength}
          {value}
          onkeydown={handleKeydown}
          oninput={(e) => onchange((e.currentTarget as HTMLTextAreaElement).value)}
        ></textarea>
      {/if}
      {#if mode !== 'edit'}
        <div class="bb-preview">
          {#if value.trim().length === 0}
            <span class="empty-preview">Preview will appear here.</span>
          {:else}
            {@html rendered}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .bb-editor {
    container-type: inline-size;
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--bg-input);
    overflow: hidden;
  }
  .bb-editor.fill-height {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
  }
  .bb-editor.fill-height .bb-panes {
    /* A long preview should scroll independently of the page. */
    contain: size;
    flex: 1 0 auto;
    min-height: 176px;
    grid-template-rows: minmax(0, 1fr);
  }
  .bb-editor.fill-height textarea,
  .bb-editor.fill-height .bb-preview,
  .bb-editor.fill-height .md-left,
  .bb-editor.fill-height .md-right {
    max-height: none;
    min-height: 0;
    resize: none;
  }
  .bb-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 5px 7px;
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border);
  }
  .bb-buttons,
  .bb-modes,
  .type-tools {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    align-items: center;
  }
  .type-tools {
    border-right: 1px solid var(--border);
    padding-right: 5px;
    margin-right: 3px;
  }
  .type-tools button {
    font-size: var(--font-size);
    min-width: 24px;
  }
  .bb-modes {
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--bg-input);
  }
  .bb-modes button {
    color: var(--text-muted);
    font-weight: 500;
    padding: 0 5px;
  }
  button,
  .bb-select {
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--r-sm);
    min-height: calc(var(--ctrl-h) - 6px);
    padding: 0 5px;
    font-size: var(--font-size-sm);
    cursor: pointer;
  }
  .bb-select {
    background: var(--bg-elevated);
    padding: 0 3px;
  }
  .bb-select.size {
    width: 4.5em;
  }
  .bb-select.insert {
    width: 5.2em;
  }
  button:hover:not(:disabled),
  .bb-select:hover {
    background: var(--bg-hover);
    color: var(--text);
  }
  button:focus-visible,
  .bb-select:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }
  .bb-modes button[aria-pressed='true'],
  .apply-btn {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-border);
  }
  .clean-btn {
    color: var(--warning);
  }
  .bb-panes {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-height: 130px;
  }
  .bb-panes.mode-split {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .bb-panes > * {
    min-width: 0;
  }
  textarea {
    width: 100%;
    min-height: 130px;
    border: none;
    outline: none;
    resize: vertical;
    padding: 12px;
    background: var(--bg-input);
    font-family: var(--font-mono);
    font-size: var(--font-size);
    line-height: 1.55;
  }
  textarea:focus {
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .bb-preview {
    padding: 12px;
    background: var(--bg-elevated);
    border-left: 1px solid var(--border);
    overflow: auto;
    max-height: 440px;
    overflow-wrap: anywhere;
    font-size: var(--font-size);
    line-height: 1.55;
  }
  .mode-preview .bb-preview,
  .md-prev {
    border-left: none;
  }
  .md-left,
  .md-right {
    display: flex;
    flex-direction: column;
    min-height: 180px;
  }
  .md-left.drag-over {
    outline: 2px dashed var(--accent);
    outline-offset: -2px;
  }
  .md-left textarea,
  .md-prev {
    flex: 1;
  }
  .md-right {
    border-left: 1px solid var(--border);
    max-height: 440px;
  }
  .md-subbar {
    display: flex;
    flex-wrap: wrap;
    min-height: calc(var(--ctrl-h) + 10px);
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    background: var(--bg-card);
    border-bottom: 1px solid var(--border);
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .md-subbar .md-opts {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 5px;
  }
  .md-left .md-subbar {
    flex-wrap: nowrap;
  }
  .filename,
  .md-status {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .md-status {
    color: var(--accent);
    font-weight: 600;
  }
  .md-bbcode {
    margin: 0;
    padding: 12px;
    overflow: auto;
    flex: 1;
    font-family: var(--font-mono);
    font-size: var(--font-size);
    white-space: pre-wrap;
    word-break: break-word;
  }
  .empty-preview {
    color: var(--text-muted);
  }
  @container (max-width: 720px) {
    .bb-buttons,
    .type-tools {
      gap: 1px;
    }
    .bb-buttons > button {
      padding-inline: 4px;
    }
  }
  @container (max-width: 560px) {
    .bb-panes.mode-split {
      grid-template-columns: minmax(0, 1fr);
    }
    .bb-editor.fill-height .bb-panes.mode-split {
      grid-template-rows: repeat(2, minmax(0, 1fr));
      min-height: 375px;
    }
    .mode-split > .bb-preview,
    .md-right {
      border-left: none;
      border-top: 1px solid var(--border);
      max-height: 220px;
    }
  }
  :global(.bb-heading) {
    margin: 6px 0 4px;
    color: var(--accent);
    font-size: var(--font-size);
  }
  :global(.bb-quote) {
    margin: 6px 0;
    padding: 5px 8px;
    border-left: 2px solid var(--accent);
    background: var(--bg-card);
  }
  :global(.bb-quote-author) {
    font-weight: 600;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin-bottom: 2px;
  }
  :global(.bb-code) {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    padding: 6px 8px;
    overflow-x: auto;
    font-family: var(--font-mono);
    font-size: var(--font-size-sm);
  }
  :global(.bb-list) {
    margin: 4px 0;
    padding-left: 18px;
  }
  :global(.bb-line) {
    border: none;
    border-top: 1px solid var(--border);
    margin: 6px 0;
  }
  :global(.bb-img) {
    max-width: 100%;
    height: auto;
    border-radius: var(--r-sm);
    display: block;
    margin: 4px 0;
  }
  :global(.bb-center) {
    text-align: center;
  }
  :global(.bb-left) {
    text-align: left;
  }
  :global(.bb-right) {
    text-align: right;
  }
  :global(.bb-spoiler) {
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    padding: 4px 8px;
    margin: 4px 0;
  }
</style>
