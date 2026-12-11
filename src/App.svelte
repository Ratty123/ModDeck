<script lang="ts">
  import { releases } from './lib/stores/releases.svelte';
  import { workspace } from './lib/stores/workspace.svelte';
  import ActivityView from './routes/ActivityView.svelte';
  import ProjectsView from './routes/ProjectsView.svelte';
  import { onMount, untrack } from 'svelte';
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

  $effect(() => {
    const user = appStore.auth.user?.user_id;
    if (!user) {
      workspace.ready = false;
      appStore.activity = [];
      return;
    }
    untrack(() => {
      void workspace.start();
      void appStore.refreshActivity();
    });
    const timer = setInterval(() => {
      void workspace.syncReadmes();
      void appStore.refreshActivity();
    }, 60000);
    const unsub = api.onActivity(() => {
      void appStore.refreshActivity();
    });
    return () => {
      clearInterval(timer);
      void unsub.then((fn) => fn());
    };
  });

  let pane = $state<HTMLElement>();
  $effect(() => {
    // Each route shares the same scrolling pane.
    if (appStore.route && pane) pane.scrollTop = 0;
  });

  onMount(() => {
    void appStore.bootstrap();

    const releaseListener = api.onUploadProgress((e) => {
      if (releases.running) releases.progress = e;
    });
    let unlistenSync: (() => void) | null = null;
    let unlistenPending: (() => void) | null = null;

    void api
      .onModsSynced((payload) => {
        appStore.mods = payload.mods;
        void appStore.refreshActivity();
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
      void releaseListener.then((fn) => fn());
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
    <main class="main-pane" bind:this={pane}>
      {#if releases.running && appStore.route !== 'publish'}
        <div class="panel flow">
          <span class="grow">{releases.stage} · {releases.progress?.message ?? ''}</span>
          <button class="btn" onclick={() => (appStore.route = 'publish')}>View release</button>
          <button class="btn" disabled={releases.stopping} onclick={() => releases.stop()}>Stop</button>
        </div>
      {/if}
      <ErrorBanner error={appStore.lastError} onDismiss={() => appStore.clearError()} />
      {#if workspace.error}
        <div class="panel">
          {workspace.error} <button class="btn" onclick={() => workspace.start()}>Retry</button>
        </div>
      {:else if !workspace.ready}
        <p>Loading local projects...</p>
      {:else if appStore.route === 'activity'}
        <ActivityView />
      {:else if appStore.route === 'projects'}
        <ProjectsView />
      {:else if appStore.route === 'dashboard'}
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
    min-width: 0;
    /* WebView layout pixels already include display scaling. Measure the room left
       after the sidebar, padding and scrollbar, even when moving between displays. */
    container: workspace / inline-size;
    overflow-y: auto;
    scrollbar-gutter: stable;
    padding: var(--pad-page);
  }
  .main-pane > .panel {
    margin-bottom: var(--gap);
    overflow-wrap: anywhere;
  }
</style>
