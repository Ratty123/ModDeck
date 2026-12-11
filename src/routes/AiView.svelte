<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import ConfirmWriteDialog from '../lib/components/ConfirmWriteDialog.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { ChatTurn, DetectedCli, McpStatus, PendingAiAction, ToolCallSummary } from '../lib/types/ipc';

  const CLI_PRESETS: Record<string, { label: string; defaultModel: string }> = {
    claude_cli: { label: 'Claude CLI (Local Login)', defaultModel: '' },
    codex_cli: { label: 'Codex CLI (Local Login)', defaultModel: '' },
    agy_cli: { label: 'Antigravity CLI - agy (Local Login)', defaultModel: '' },
    gemini_cli: { label: 'Gemini CLI (Local Login)', defaultModel: '' },
  };

  const HTTP_PRESETS: Record<string, { label: string; baseUrl: string; model: string }> = {
    ollama: { label: 'Ollama (Local)', baseUrl: 'http://localhost:11434/v1', model: 'qwen2.5:14b' },
    lmstudio: { label: 'LM Studio (Local)', baseUrl: 'http://localhost:1234/v1', model: 'local-model' },
    openai: { label: 'OpenAI (API Key)', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini' },
    openrouter: {
      label: 'OpenRouter (API Key)',
      baseUrl: 'https://openrouter.ai/api/v1',
      model: 'anthropic/claude-3.5-sonnet',
    },
    gemini: {
      label: 'Gemini (API Key)',
      baseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai',
      model: 'gemini-2.5-flash',
    },
    custom: { label: 'Custom OpenAI-compatible', baseUrl: '', model: '' },
  };

  let tab = $state<'chat' | 'mcp' | 'approvals'>('chat');

  interface UiChatEntry extends ChatTurn {
    tools?: ToolCallSummary[];
  }
  let messages = $state<UiChatEntry[]>([]);
  let promptInput = $state('');
  let chatBusy = $state(false);

  let aiProvider = $state(appStore.settings.ai_provider);
  let aiBaseUrl = $state(appStore.settings.ai_base_url);
  let aiModel = $state(appStore.settings.ai_model);
  let aiCliPath = $state(appStore.settings.ai_cli_path);
  let aiKeyInput = $state('');
  let hasAiKey = $state(false);
  let savingConfig = $state(false);
  let detectedClis = $state<DetectedCli[]>([]);

  let mcpStatus = $state<McpStatus | null>(null);
  let mcpPort = $state(appStore.settings.mcp_http_port);
  let mcpBusy = $state(false);

  let confirmingAction = $state<PendingAiAction | null>(null);
  let approvalBusy = $state(false);

  let isCli = $derived(aiProvider.endsWith('_cli'));
  let activeCliInfo = $derived(detectedClis.find((c) => c.id === aiProvider) ?? null);

  async function refreshMcp() {
    try {
      mcpStatus = await api.mcpGetStatus();
      mcpPort = mcpStatus.http_port;
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function refreshKeyAndClis() {
    try {
      const [hasKey, clis] = await Promise.all([api.aiHasApiKey(), api.aiDetectClis()]);
      hasAiKey = hasKey;
      detectedClis = clis;
    } catch {
      // Non-fatal
    }
  }

  function applyPreset(providerId: string) {
    aiProvider = providerId;
    if (providerId in CLI_PRESETS) {
      aiModel = '';
    } else {
      const p = HTTP_PRESETS[providerId];
      if (p && providerId !== 'custom') {
        aiBaseUrl = p.baseUrl;
        aiModel = p.model;
      }
    }
  }

  async function saveAiConfig() {
    savingConfig = true;
    try {
      await appStore.updateSettings({
        ai_provider: aiProvider,
        ai_base_url: aiBaseUrl,
        ai_model: aiModel,
        ai_cli_path: aiCliPath,
      });
      if (!isCli && aiKeyInput.trim()) {
        await api.aiSaveApiKey(aiKeyInput.trim());
        aiKeyInput = '';
        await refreshKeyAndClis();
      }
      appStore.pushToast('success', 'Saved AI provider configuration.');
    } catch (e) {
      appStore.setError(e);
    } finally {
      savingConfig = false;
    }
  }

  async function clearAiKey() {
    try {
      await api.aiClearApiKey();
      await refreshKeyAndClis();
      appStore.pushToast('info', 'Removed AI API key from OS keychain.');
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function sendChat(customPrompt?: string) {
    const text = (customPrompt ?? promptInput).trim();
    if (!text || chatBusy) return;
    if (!customPrompt) promptInput = '';

    // Ensure any unsaved provider selection is persisted before invoking backend chat.
    if (
      aiProvider !== appStore.settings.ai_provider ||
      aiModel !== appStore.settings.ai_model ||
      aiBaseUrl !== appStore.settings.ai_base_url ||
      aiCliPath !== appStore.settings.ai_cli_path
    ) {
      await saveAiConfig();
    }

    const nextHistory: UiChatEntry[] = [...messages, { role: 'user', content: text }];
    messages = nextHistory;
    chatBusy = true;
    try {
      const res = await api.aiChatSend(nextHistory.map((m) => ({ role: m.role, content: m.content })));
      messages = [...nextHistory, { role: 'assistant', content: res.reply, tools: res.tool_events }];
      if (res.pending_actions_created.length > 0) {
        await appStore.refreshPendingActions();
        appStore.pushToast(
          'info',
          `${res.pending_actions_created.length} proposed write(s) queued for approval.`,
        );
      }
    } catch (e) {
      appStore.setError(e);
    } finally {
      chatBusy = false;
    }
  }

  async function toggleMcpServer(enable: boolean) {
    mcpBusy = true;
    try {
      mcpStatus = await api.mcpSetEnabled(enable, Number(mcpPort) || 47821);
      appStore.settings = {
        ...appStore.settings,
        mcp_http_enabled: mcpStatus.http_enabled,
        mcp_http_port: mcpStatus.http_port,
      };
      appStore.pushToast(
        'info',
        mcpStatus.http_running
          ? `MCP HTTP server listening on 127.0.0.1:${mcpStatus.http_port}`
          : 'MCP HTTP server stopped.',
      );
    } catch (e) {
      appStore.setError(e);
    } finally {
      mcpBusy = false;
    }
  }

  async function regenerateMcpToken() {
    try {
      await api.mcpRegenerateToken();
      await refreshMcp();
      appStore.pushToast('success', 'Regenerated local MCP bearer token.');
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function copyText(text: string, label: string) {
    try {
      await navigator.clipboard.writeText(text);
      appStore.pushToast('success', `Copied ${label}.`);
    } catch {
      appStore.pushToast('warning', 'Could not access clipboard.');
    }
  }

  async function approveAction() {
    if (!confirmingAction) return;
    approvalBusy = true;
    try {
      const done = await api.approvePendingAiAction(confirmingAction.id);
      confirmingAction = null;
      await appStore.refreshPendingActions();
      appStore.pushToast('success', done.result_message ?? 'Approved action executed.');
    } catch (e) {
      appStore.setError(e);
    } finally {
      approvalBusy = false;
    }
  }

  async function rejectAction(id: number) {
    try {
      await api.rejectPendingAiAction(id);
      await appStore.refreshPendingActions();
    } catch (e) {
      appStore.setError(e);
    }
  }

  onMount(() => {
    void refreshMcp();
    void refreshKeyAndClis();
    void appStore.refreshPendingActions();

    let unlistenActivity: (() => void) | null = null;
    let unlistenPending: (() => void) | null = null;

    void api
      .onMcpActivity(() => {
        void refreshMcp();
      })
      .then((fn) => {
        unlistenActivity = fn;
      });
    void api
      .onAiActionPending(() => {
        void appStore.refreshPendingActions();
      })
      .then((fn) => {
        unlistenPending = fn;
      });

    return () => {
      unlistenActivity?.();
      unlistenPending?.();
    };
  });
</script>

<section class="page">
  <header class="page-heading">
    <h1>AI &amp; MCP</h1>
  </header>
  <nav class="section-tabs" aria-label="AI &amp; MCP views">
    <button aria-pressed={tab === 'chat'} onclick={() => (tab = 'chat')}> Assistant Chat </button>
    <button
      aria-pressed={tab === 'mcp'}
      onclick={() => {
        tab = 'mcp';
        void refreshMcp();
      }}
    >
      MCP Server
    </button>
    <button
      aria-pressed={tab === 'approvals'}
      onclick={() => {
        tab = 'approvals';
        void appStore.refreshPendingActions();
      }}
    >
      Pending Approvals ({appStore.pendingApprovalCount})
    </button>
  </nav>

  {#if tab === 'chat'}
    <div class="chat-layout">
      <aside class="panel config-col">
        <h2 class="panel-title">Model Provider</h2>
        <div class="form-stack">
          <label>
            Provider
            <select
              class="select"
              value={aiProvider}
              onchange={(e) => applyPreset((e.currentTarget as HTMLSelectElement).value)}
            >
              <optgroup label="Local AI CLIs (No API Key)">
                {#each Object.entries(CLI_PRESETS) as [id, p]}
                  {@const info = detectedClis.find((c) => c.id === id)}
                  <option value={id}>
                    {p.label}{info ? (info.installed ? ' [Installed]' : ' [Not on PATH]') : ''}
                  </option>
                {/each}
              </optgroup>
              <optgroup label="HTTP / API Key Providers">
                {#each Object.entries(HTTP_PRESETS) as [id, p]}
                  <option value={id}>{p.label}</option>
                {/each}
              </optgroup>
            </select>
          </label>

          {#if isCli}
            <div class="cli-status-box">
              {#if activeCliInfo?.installed}
                <div class="ok-text">Detected: <code>{activeCliInfo.resolved_path}</code></div>
              {:else}
                <div class="warn-text">Not detected on PATH. Install the CLI or set a custom path below.</div>
              {/if}
              <div class="cli-hint">
                {#if aiProvider === 'claude_cli'}
                  Uses your Claude CLI login and automatically attaches ModDeck MCP tools.
                {:else}
                  Uses your local CLI login with cached ModDeck mod context attached.
                {/if}
              </div>
            </div>

            <label>
              CLI Executable Override (optional)
              <input
                type="text"
                class="input mono"
                bind:value={aiCliPath}
                placeholder="Auto-detect on PATH"
              />
            </label>
            <label>
              Model Override (optional)
              <input
                type="text"
                class="input mono"
                bind:value={aiModel}
                placeholder="Leave blank for CLI default"
              />
            </label>
          {:else}
            <label>
              Base URL (OpenAI-compat)
              <input type="text" class="input mono" bind:value={aiBaseUrl} />
            </label>
            <label>
              Model
              <input type="text" class="input mono" bind:value={aiModel} />
            </label>
            <label>
              API Key ({hasAiKey ? 'saved in keychain' : 'optional for local'})
              <input
                type="password"
                class="input mono"
                bind:value={aiKeyInput}
                placeholder={hasAiKey ? 'Replace saved key...' : 'Paste key if required'}
              />
            </label>
          {/if}

          <div class="btn-row">
            <button class="btn btn-primary" onclick={saveAiConfig} disabled={savingConfig}>
              {savingConfig ? 'Saving...' : 'Save Provider'}
            </button>
            {#if !isCli && hasAiKey}
              <button class="btn" onclick={clearAiKey}>Clear Key</button>
            {/if}
            <button class="btn" onclick={refreshKeyAndClis} title="Re-scan installed CLIs"
              >Re-scan CLIs</button
            >
          </div>
        </div>

        <h3 class="panel-title" style="margin-top: 12px;">Quick Prompts</h3>
        <div class="quick-prompts">
          <button
            class="btn btn-xs"
            onclick={() =>
              sendChat('Summarize all open bugs across my mods and highlight high priority ones.')}
          >
            Summarize open bugs
          </button>
          <button
            class="btn btn-xs"
            onclick={() => sendChat('Which mods have unread comments or recent activity?')}
          >
            Check comment alerts
          </button>
          <button
            class="btn btn-xs"
            onclick={() => sendChat('Compare downloads and endorsements across all my mods.')}
          >
            Compare mod stats
          </button>
        </div>
      </aside>

      <div class="panel chat-col">
        <div class="chat-log">
          {#if messages.length === 0}
            <div class="chat-empty">
              Ask the assistant to inspect your mods, check bugs, analyze stats, draft BBCode, or propose
              updates. Any Nexus write requires your approval.
            </div>
          {:else}
            {#each messages as msg}
              <div class="msg msg-{msg.role}">
                <div class="msg-role">{msg.role === 'user' ? 'You' : 'ModDeck AI'}</div>
                {#if msg.tools && msg.tools.length > 0}
                  <div class="tool-pills">
                    {#each msg.tools as t}
                      <span class="tool-pill" class:tool-err={!t.ok}>{t.tool_name}</span>
                    {/each}
                  </div>
                {/if}
                <div class="msg-body">{msg.content}</div>
              </div>
            {/each}
          {/if}
        </div>

        <form
          class="chat-input-row"
          onsubmit={(e) => {
            e.preventDefault();
            void sendChat();
          }}
        >
          <input
            type="text"
            class="input chat-input"
            bind:value={promptInput}
            aria-label="Message"
            placeholder="Ask about your mods..."
            disabled={chatBusy}
          />
          <button type="submit" class="btn btn-primary" disabled={chatBusy || !promptInput.trim()}>
            {chatBusy ? 'Running...' : 'Send'}
          </button>
        </form>
      </div>
    </div>
  {:else if tab === 'mcp'}
    <div class="two-col">
      <section class="panel">
        <h2 class="panel-title">Localhost HTTP MCP Server</h2>
        <p class="page-sub">
          Binds strictly to <code>127.0.0.1</code> with a bearer token stored in your OS keychain.
        </p>

        {#if mcpStatus}
          <div class="status-line tnum">
            <span>Status:</span>
            <strong class:ok-text={mcpStatus.http_running}>
              {mcpStatus.http_running ? `Running on ${mcpStatus.http_url}` : 'Stopped'}
            </strong>
          </div>

          <div class="mcp-controls">
            <label>
              Port
              <input
                type="number"
                class="input mono"
                style="width: 90px;"
                bind:value={mcpPort}
                min={1024}
                max={65535}
              />
            </label>
            {#if mcpStatus.http_running}
              <button class="btn btn-danger" onclick={() => toggleMcpServer(false)} disabled={mcpBusy}
                >Stop Server</button
              >
            {:else}
              <button class="btn btn-primary" onclick={() => toggleMcpServer(true)} disabled={mcpBusy}
                >Start HTTP MCP</button
              >
            {/if}
            <button class="btn" onclick={regenerateMcpToken}>Regenerate Token</button>
          </div>

          <div class="snippet-block">
            <div class="snippet-head">
              <strong>CLI Quick-Register Commands (Stdio)</strong>
            </div>
            <div class="cmd-list">
              <div class="cmd-row">
                <code>{mcpStatus.claude_mcp_cmd}</code>
                <button
                  class="btn btn-xs"
                  onclick={() => copyText(mcpStatus!.claude_mcp_cmd, 'Claude MCP command')}>Copy</button
                >
              </div>
              <div class="cmd-row">
                <code>{mcpStatus.agy_mcp_cmd}</code>
                <button
                  class="btn btn-xs"
                  onclick={() => copyText(mcpStatus!.agy_mcp_cmd, 'Antigravity CLI MCP command')}>Copy</button
                >
              </div>
              <div class="cmd-row">
                <code>{mcpStatus.codex_mcp_cmd}</code>
                <button
                  class="btn btn-xs"
                  onclick={() => copyText(mcpStatus!.codex_mcp_cmd, 'Codex MCP command')}>Copy</button
                >
              </div>
            </div>
          </div>

          <div class="snippet-block">
            <div class="snippet-head">
              <strong>Stdio JSON Config (Claude Desktop / Cursor / Antigravity)</strong>
              <button
                class="btn btn-xs"
                onclick={() => copyText(mcpStatus!.stdio_config_json, 'Stdio MCP config')}>Copy JSON</button
              >
            </div>
            <pre class="code-box">{mcpStatus.stdio_config_json}</pre>
          </div>

          <div class="snippet-block">
            <div class="snippet-head">
              <strong>HTTP Client JSON Config</strong>
              <button
                class="btn btn-xs"
                onclick={() => copyText(mcpStatus!.http_config_json, 'HTTP MCP config')}>Copy JSON</button
              >
            </div>
            <pre class="code-box">{mcpStatus.http_config_json}</pre>
          </div>
        {/if}
      </section>

      <section class="panel">
        <h2 class="panel-title">Recent MCP Activity &amp; Safety Rules</h2>
        <ul class="safety-list">
          <li>Read tools run immediately against local SQLite or Nexus APIs.</li>
          <li>Draft tools save only to local SQLite.</li>
          <li>
            All Nexus write tools (<code>propose_*</code>) queue inside <strong>Pending Approvals</strong> and never
            execute without your click.
          </li>
        </ul>

        {#if mcpStatus && mcpStatus.recent_activity.length > 0}
          <table class="data-table tnum" style="margin-top: 8px;">
            <thead>
              <tr>
                <th>Time</th>
                <th>Method</th>
                <th>Tool</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {#each mcpStatus.recent_activity as ev}
                <tr>
                  <td>{new Date(ev.timestamp).toLocaleTimeString()}</td>
                  <td><code>{ev.method}</code></td>
                  <td><code>{ev.tool_name ?? '-'}</code></td>
                  <td class:ok-text={ev.ok} class:err-text={!ev.ok}>{ev.detail}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="page-sub" style="margin-top: 10px;">No HTTP MCP calls recorded in this session yet.</p>
        {/if}
      </section>
    </div>
  {:else}
    <section class="panel">
      <h2 class="panel-title">AI &amp; MCP Proposed Nexus Writes</h2>
      {#if appStore.pendingActions.length === 0}
        <p class="page-sub">No pending or resolved proposals yet.</p>
      {:else}
        <table class="data-table tnum">
          <thead>
            <tr>
              <th>ID</th>
              <th>Source</th>
              <th>Target</th>
              <th>Endpoint</th>
              <th>Reason</th>
              <th>Status</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            {#each appStore.pendingActions as item (item.id)}
              <tr>
                <td>#{item.id}</td>
                <td><code>{item.source}</code></td>
                <td>{item.target_label}</td>
                <td><code>{item.endpoint}</code></td>
                <td>{item.reason}</td>
                <td><span class="status-tag tag-{item.status}">{item.status}</span></td>
                <td>
                  {#if item.status === 'pending'}
                    <div class="btn-row">
                      <button class="btn btn-xs btn-primary" onclick={() => (confirmingAction = item)}>
                        Review &amp; Approve
                      </button>
                      <button class="btn btn-xs" onclick={() => rejectAction(item.id)}> Reject </button>
                    </div>
                  {:else}
                    <span class="page-sub">{item.result_message ?? '-'}</span>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  {/if}

  <ConfirmWriteDialog
    open={confirmingAction !== null}
    title="Approve AI / MCP Proposed Write"
    targetLabel={confirmingAction?.target_label ?? ''}
    endpointLabel={confirmingAction?.endpoint ?? ''}
    description={confirmingAction ? `Proposed by ${confirmingAction.source}: ${confirmingAction.reason}` : ''}
    diffSections={confirmingAction
      ? [{ label: 'Exact JSON Payload', before: '', after: confirmingAction.payload_json }]
      : []}
    confirmLabel="Approve & Send to Nexus"
    busy={approvalBusy}
    onConfirm={approveAction}
    onCancel={() => (confirmingAction = null)}
  />
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    height: 100%;
    overflow-wrap: anywhere;
  }
  .chat-layout {
    display: grid;
    grid-template-columns: clamp(264px, 24%, 400px) minmax(0, 1fr);
    gap: var(--gap);
    flex: 1;
    min-height: min(360px, 65vh);
  }
  .config-col {
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
  }
  .form-stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .form-stack label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .cli-status-box {
    padding: 6px 8px;
    border-radius: var(--r-sm);
    border: 1px solid var(--border);
    background: var(--bg-input);
    font-size: var(--font-size-xs);
    word-break: break-all;
  }
  .cli-hint {
    margin-top: 3px;
    color: var(--text-muted);
    word-break: normal;
  }
  .btn-row {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }
  .quick-prompts {
    display: flex;
    flex-direction: column;
    gap: 4px;
    align-items: flex-start;
  }
  .quick-prompts .btn {
    max-width: 100%;
    min-height: calc(var(--ctrl-h) - 4px);
    height: auto;
    white-space: normal;
    text-align: left;
  }
  .chat-col {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: min(360px, 65vh);
  }
  .chat-log {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 4px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
  }
  .chat-empty {
    max-width: 440px;
    margin: auto;
    padding: 24px;
    line-height: 1.55;
    text-align: center;
    color: var(--text-muted);
    font-size: var(--font-size-sm);
  }
  .msg {
    padding: 7px 9px;
    border-radius: var(--r-sm);
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  .msg-user {
    border-left: 2px solid var(--accent);
  }
  .msg-assistant {
    border-left: 2px solid var(--info);
  }
  .msg-role {
    font-size: var(--font-size-xs);
    font-weight: 700;
    text-transform: uppercase;
    color: var(--text-muted);
    margin-bottom: 3px;
  }
  .msg-body {
    max-width: 115ch;
    white-space: pre-wrap;
    font-size: var(--font-size-sm);
  }
  .tool-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-bottom: 4px;
  }
  .tool-pill {
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    padding: 1px 5px;
    border-radius: var(--r-sm);
    background: var(--success-soft);
    color: var(--success);
  }
  .tool-err {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .chat-input-row {
    display: flex;
    gap: 6px;
  }
  .chat-input {
    flex: 1;
  }
  .two-col {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--gap);
  }
  .status-line {
    display: flex;
    gap: 6px;
    margin: 8px 0;
    font-size: var(--font-size-sm);
  }
  .mcp-controls {
    flex-wrap: wrap;
    display: flex;
    align-items: flex-end;
    gap: 8px;
    margin-bottom: 10px;
  }
  .mcp-controls label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .snippet-block {
    margin-top: 10px;
  }
  .snippet-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
    font-size: var(--font-size-xs);
  }
  .cmd-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .cmd-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 4px 7px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    font-size: var(--font-size-xs);
    overflow-x: auto;
  }
  .code-box {
    margin: 0;
    padding: 8px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    font-size: var(--font-size-xs);
    overflow-x: auto;
  }
  .safety-list {
    margin: 0;
    padding-left: 16px;
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  .status-tag {
    font-size: var(--font-size-xs);
    padding: 1px 5px;
    border-radius: var(--r-sm);
    text-transform: uppercase;
    font-weight: 600;
  }
  .tag-pending {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .tag-executed {
    background: var(--success-soft);
    color: var(--success);
  }
  .tag-rejected,
  .tag-failed {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .ok-text {
    color: var(--success);
  }
  .warn-text {
    color: var(--warning);
  }
  .err-text {
    color: var(--danger);
  }
  @container workspace (max-width: 860px) {
    .two-col {
      grid-template-columns: 1fr;
    }
  }
</style>
