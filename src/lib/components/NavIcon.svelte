<script lang="ts">
  export type NavIconName =
    | 'dashboard'
    | 'activity'
    | 'projects'
    | 'stats'
    | 'bugs'
    | 'editor'
    | 'publish'
    | 'ai'
    | 'settings'
    | 'sync';

  interface Props {
    name: NavIconName;
    size?: number;
    spin?: boolean;
  }

  let { name, size = 14, spin = false }: Props = $props();
</script>

<svg
  class="nav-icon"
  class:spin
  viewBox="0 0 16 16"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="square"
  stroke-linejoin="miter"
  aria-hidden="true"
>
  {#if name === 'dashboard'}
    <rect x="2" y="2" width="5" height="5" />
    <rect x="9" y="2" width="5" height="5" />
    <rect x="2" y="9" width="5" height="5" />
    <rect x="9" y="9" width="5" height="5" />
  {:else if name === 'activity'}
    <path d="M2 12H14L12.5 10V6a4.5 4.5 0 0 0-9 0v4zM7 14h2"/>
  {:else if name === 'projects'}
    <path d="M1 3h5l2 2h7v8H1zM1 7h14"/>
  {:else if name === 'stats'}
    <path d="M2 13.5H14" />
    <path d="M3.5 11V8" />
    <path d="M7.5 11V5" />
    <path d="M11.5 11V3" />
    <polyline points="3 6.5 7.5 3.5 11.5 5 14 2" stroke-width="1.2" />
  {:else if name === 'bugs'}
    <rect x="5" y="5" width="6" height="8" rx="2.5" />
    <path d="M6.5 5V3.5C6.5 2.7 7.2 2 8 2C8.8 2 9.5 2.7 9.5 3.5V5" />
    <path d="M2.5 7.5H5" />
    <path d="M11 7.5H13.5" />
    <path d="M2.5 11H5" />
    <path d="M11 11H13.5" />
    <path d="M8 5V13" stroke-width="1.2" />
  {:else if name === 'editor'}
    <path d="M3 2.5H10L13 5.5V13.5H3V2.5Z" />
    <path d="M5.5 7.5H10.5" />
    <path d="M5.5 10.5H9" />
  {:else if name === 'publish'}
    <path d="M8 11V2.5" />
    <polyline points="4.5 6 8 2.5 11.5 6" />
    <path d="M2.5 10.5V13.5H13.5V10.5" />
  {:else if name === 'ai'}
    <polygon points="8,1.8 9.6,5.8 13.8,6.2 10.5,9 11.5,13.2 8,10.8 4.5,13.2 5.5,9 2.2,6.2 6.4,5.8" />
  {:else if name === 'settings'}
    <circle cx="8" cy="8" r="2.3" />
    <path d="M8 1.8V3.4M8 12.6V14.2M1.8 8H3.4M12.6 8H14.2M3.6 3.6L4.8 4.8M11.2 11.2L12.4 12.4M12.4 3.6L11.2 4.8M4.8 11.2L3.6 12.4" />
  {:else if name === 'sync'}
    <path d="M13 4.8A5.5 5.5 0 0 0 3.4 5" />
    <polyline points="2.5 2.5 3.2 5.4 6.1 4.9" />
    <path d="M3 11.2A5.5 5.5 0 0 0 12.6 11" />
    <polyline points="13.5 13.5 12.8 10.6 9.9 11.1" />
  {/if}
</svg>

<style>
  .nav-icon {
    display: inline-block;
    flex-shrink: 0;
  }
  .spin {
    animation: moddeck-spin 0.9s linear infinite;
  }
  @keyframes moddeck-spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }
</style>
