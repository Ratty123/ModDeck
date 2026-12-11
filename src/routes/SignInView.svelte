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
  <section class="signin-card" aria-labelledby="signin-heading">
    <BrandLogo size={52} />
    <div class="signin-body">
      <h1 id="signin-heading">Connect to Nexus Mods</h1>
      <p>Enter your personal API key to open your dashboard.</p>

      <ErrorBanner error={localError} onDismiss={() => (localError = null)} />

      <form onsubmit={handleSignIn} class="signin-form">
        <div class="field-head">
          <label for="nexus-key">Personal API key</label>
          <button type="button" class="key-link" onclick={openApiKeysPage}>
            Get a key on Nexus
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor"
              stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M6 3H3v10h10v-3M9 2h5v5M7 9l7-7"/>
            </svg>
          </button>
        </div>
        <input id="nexus-key" type="password" class="input mono" bind:value={apiKeyInput}
          placeholder="Paste your key" autocomplete="off" spellcheck={false} aria-describedby="storage-note" />
        <button type="submit" class="btn btn-primary" disabled={busy}>
          {busy ? 'Connecting...' : 'Sign in'}
        </button>
      </form>

      <p id="storage-note">
        ModDeck saves your key in your system’s credential manager and discards the email address Nexus returns.
      </p>
    </div>
  </section>
</main>

<style>
  .signin-wrap {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: clamp(16px, 5vh, 60px) 20px;
  }
  .signin-card {
    display: grid;
    justify-items: start;
    gap: clamp(16px, 3.5vh, 36px);
    width: min(100%, 32rem);
  }
  .signin-body {
    width: 100%;
    border-top: 1px solid var(--border-strong);
    padding-top: clamp(14px, 3vh, 30px);
  }
  h1 {
    margin: 0 0 6px;
    font-size: var(--font-size-h1);
    line-height: 1.24;
    letter-spacing: -.025em;
    font-weight: 600;
  }
  p {
    margin: 0;
    color: var(--text-muted);
  }
  .signin-form {
    display: grid;
    gap: 9px;
    margin: clamp(14px, 3.5vh, 28px) 0 17px;
  }
  .field-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
  }
  label {
    font-weight: 600;
  }
  .key-link {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--accent);
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
    font-size: var(--font-size-sm);
  }
  .key-link:hover {
    text-decoration: underline;
  }
  .input, .btn {
    height: calc(var(--ctrl-h) + 10px);
    font-size: var(--font-size);
  }
  .input {
    width: 100%;
    padding-inline: 12px;
  }
  .btn {
    margin-top: 4px;
  }
  #storage-note {
    font-size: var(--font-size-sm);
    line-height: 1.5;
  }
</style>
