<script lang="ts">
  import { onMount } from 'svelte';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { api } from './lib/api/commands';
  import BrandLogo from './lib/components/BrandLogo.svelte';
  import ErrorBanner from './lib/components/ErrorBanner.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import ToastHost from './lib/components/ToastHost.svelte';
  import { appStore } from './lib/stores/app.svelte';
  import AiView from './routes/AiView.svelte';
  import BugsView from './routes/BugsView.svelte';
  import DashboardView from './routes/DashboardView.svelte';
  import EditorView from './routes/EditorView.svelte';
  import PublishView from './routes/PublishView.svelte';
  import SettingsView from './routes/SettingsView.svelte';
  import SignInView from './routes/SignInView.svelte';
  import StatsView from './routes/StatsView.svelte';

  onMount(() => {
    void appStore.bootstrap();

    let unlistenSync: (() => void) | null = null;
    let unlistenPending: (() => void) | null = null;

    void api
      .onModsSynced((payload) => {
        appStore.mods = payload.mods;
        appStore.lastSyncedAt = new Date().toLocaleTimeString();
        void appStore.refreshRateLimits();
      })
      .then((fn) => {
        unlistenSync = fn;
      });

    void api
      .onAiActionPending(() => {
        void appStore.refreshPendingActions();
      })
      .then((fn) => {
        unlistenPending = fn;
      });

    const handleExternalLinkClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      const anchor = target?.closest('a[href]') as HTMLAnchorElement | null;
      if (!anchor) return;
      const href = anchor.getAttribute('href')?.trim() ?? '';
      if (href.startsWith('https://') || href.startsWith('http://')) {
        e.preventDefault();
        void openUrl(href).catch((err) => appStore.setError(err));
      }
    };
    document.addEventListener('click', handleExternalLinkClick);

    return () => {
      document.removeEventListener('click', handleExternalLinkClick);
      unlistenSync?.();
      unlistenPending?.();
    };
  });
</script>

{#if !appStore.authChecked}
  <main class="boot-screen">
    <BrandLogo size={28} />
    <p>Checking saved Nexus Mods session...</p>
  </main>
{:else if !appStore.auth.signed_in}
  <SignInView />
{:else}
  <div class="app-shell">
    <Sidebar />
    <main class="main-pane">
      <ErrorBanner error={appStore.lastError} onDismiss={() => appStore.clearError()} />
      {#if appStore.route === 'dashboard'}
        <DashboardView />
      {:else if appStore.route === 'stats'}
        <StatsView />
      {:else if appStore.route === 'bugs'}
        <BugsView />
      {:else if appStore.route === 'editor'}
        <EditorView />
      {:else if appStore.route === 'publish'}
        <PublishView />
      {:else if appStore.route === 'ai'}
        <AiView />
      {:else if appStore.route === 'settings'}
        <SettingsView />
      {/if}
    </main>
  </div>
{/if}

<ToastHost />

<style>
  .boot-screen {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    font-size: var(--font-size-sm);
  }
  .app-shell {
    display: flex;
    height: 100vh;
    overflow: hidden;
  }
  .main-pane {
    flex: 1;
    overflow-y: auto;
    padding: var(--pad-page);
  }
</style>
