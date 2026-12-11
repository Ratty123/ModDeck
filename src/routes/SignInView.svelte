<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { api, parseUiError } from '../lib/api/commands';
  import BrandLogo from '../lib/components/BrandLogo.svelte';
  import ErrorBanner from '../lib/components/ErrorBanner.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { UiError } from '../lib/types/ipc';

  let apiKeyInput = $state('');
  let busy = $state(false);
  let localError = $state<UiError | null>(null);

  async function handleSignIn(e: Event) {
    e.preventDefault();
    if (!apiKeyInput.trim()) {
      localError = {
        code: 'EMPTY_KEY',
        message: 'Paste your personal Nexus Mods API key first.',
        hint: 'Copy the key from next.nexusmods.com/settings/api-keys.',
      };
      return;
    }

    busy = true;
    localError = null;
    try {
      const status = await api.signInWithApiKey(apiKeyInput);
      apiKeyInput = '';
      appStore.auth = status;
      appStore.pushToast('success', `Signed in as ${status.user?.name ?? 'author'}.`);
      await appStore.syncNow();
    } catch (err) {
      localError = parseUiError(err);
    } finally {
      busy = false;
    }
  }

  async function openApiKeysPage() {
    await openUrl('https://next.nexusmods.com/settings/api-keys');
  }
</script>

<main class="signin-wrap">
  <section class="signin-card panel">
    <div class="brand-row">
      <BrandLogo size={28} />
      <div class="brand-copy">
        <h1>ModDeck</h1>
        <p class="subtitle">Sign in with your Nexus Mods API key</p>
      </div>
    </div>

    <ErrorBanner error={localError} onDismiss={() => (localError = null)} />

    <form onsubmit={handleSignIn} class="signin-form">
      <label for="nexus-key">Personal Nexus Mods API Key</label>
      <input
        id="nexus-key"
        type="password"
        class="input mono"
        bind:value={apiKeyInput}
        placeholder="Paste your API key here"
        autocomplete="off"
        spellcheck={false}
      />

      <div class="actions">
        <button type="submit" class="btn btn-primary" disabled={busy}>
          {busy ? 'Validating...' : 'Validate & Sign In'}
        </button>
        <button type="button" class="btn" onclick={openApiKeysPage}>
          Open Nexus API Keys
        </button>
      </div>
    </form>

    <div class="privacy-note">
      <strong>Key &amp; privacy boundary</strong>
      <ul>
        <li>API key is stored in the OS keychain (Windows Credential Manager).</li>
        <li>Keys are never written to config files, logs, or SQLite.</li>
        <li>Only Rust contacts Nexus Mods (<code>api.nexusmods.com</code>).</li>
        <li>Validation email is discarded and never stored.</li>
      </ul>
    </div>
  </section>
</main>

<style>
  .signin-wrap {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .signin-card {
    width: min(35rem, 100%);
    padding: 16px;
    background: var(--bg-elevated);
  }
  .brand-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 12px;
  }
  .brand-copy {
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: var(--font-size-h2);
    font-weight: 600;
    color: var(--text);
    line-height: 1.2;
  }
  .subtitle {
    margin: 1px 0 0;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .signin-form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  label {
    font-weight: 600;
    font-size: var(--font-size-sm);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 2px;
  }
  .privacy-note {
    margin-top: 14px;
    padding: 8px 10px;
    border-radius: var(--r-md);
    background: var(--bg-input);
    border: 1px solid var(--border);
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .privacy-note strong {
    color: var(--text);
  }
  .privacy-note ul {
    margin: 4px 0 0;
    padding-left: 16px;
  }
</style>
