<script lang="ts">
  interface Props {
    size?: number;
  }

  let { size = 26 }: Props = $props();
</script>

<svg
  class="moddeck-logo"
  viewBox="0 0 64 64"
  width={size}
  height={size}
  aria-hidden="true"
>
  <rect
    x="4"
    y="4"
    width="56"
    height="56"
    rx="10"
    style="fill: var(--brand-tile, #16181d); stroke: var(--brand-border, #2d313b)"
    stroke-width="1.5"
  />
  <rect x="15" y="18" width="6" height="6" rx="1.2" style="fill: var(--accent, #d9822b)" />
  <rect x="24" y="18" width="25" height="6" rx="1.2" style="fill: var(--brand-bar-1, #eef0f4)" />
  <rect x="15" y="29" width="34" height="6" rx="1.2" style="fill: var(--brand-bar-2, #b8bfcc)" />
  <rect x="15" y="40" width="26" height="6" rx="1.2" style="fill: var(--brand-bar-3, #68707f)" />
</svg>

<style>
  .moddeck-logo {
    display: block;
    flex-shrink: 0;
  }
</style>
