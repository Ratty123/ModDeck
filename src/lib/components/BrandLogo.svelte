<script lang="ts">
  let { size = 32 }: { size?: number } = $props();
</script>

<span class="brand" role="img" aria-label="ModDeck" style:--mark={size + 'px'}>
  <img src="/favicon.svg" width={size} height={size} alt="" />
  <svg viewBox="0 0 205 36" aria-hidden="true" fill="currentColor" fill-rule="evenodd">
    <path d="M1 34V2h7.6L18 16 27.4 2H35v32h-7.5V14L18 28 8.5 14v20Z"/>
    <path d="M51 9a12.7 12.7 0 1 1 0 25.4A12.7 12.7 0 1 1 51 9Zm0 6.1c-3.3 0-5.3 2.7-5.3 6.6s2 6.6 5.3 6.6 5.3-2.7 5.3-6.6-2-6.6-5.3-6.6Z"/>
    <path d="M83.4 1h7.3v33h-7.2v-2.8c-1.6 2.1-4 3.2-7.1 3.2-6.1 0-10.5-5.2-10.5-12.7S70.3 9 76.4 9c3 0 5.4 1 7 3.1Zm-5.1 14.1c-3.2 0-5.2 2.7-5.2 6.6s2 6.6 5.2 6.6c3.3 0 5.3-2.7 5.3-6.6s-2-6.6-5.3-6.6Z"/>
    <path d="M95 2h12c10.8 0 17 6.2 17 16s-6.2 16-17 16H95Zm7.7 6.7v18.6h4.2c6.1 0 9.2-3.4 9.2-9.3s-3.1-9.3-9.2-9.3Z"/>
    <path d="M150.2 23.8h-16.7c.5 3.2 2.4 5 5.5 5 2.2 0 3.7-.9 4.5-2.4h6.5c-1.2 5-5.4 8-11.3 8-7.6 0-12.5-5-12.5-12.6S131.3 9 138.6 9c7 0 11.7 4.9 11.7 12.2Zm-16.7-4.6h9.8c-.3-3-2-4.8-4.8-4.8-2.7 0-4.5 1.7-5 4.8Z"/>
    <path d="M176 18.9h-7c-.5-2.5-2-3.8-4.4-3.8-3.2 0-5 2.4-5 6.6s1.8 6.6 5 6.6c2.4 0 4-1.4 4.5-3.9h7c-.7 6-5 10-11.6 10-7.4 0-12.2-5.2-12.2-12.7S157.1 9 164.5 9c6.6 0 10.9 3.9 11.5 9.9Z"/>
    <path d="M179 1h7.3v18.6l8.4-10h8.6l-9.4 10.3L204 34h-8.8l-6.2-9-2.7 3v6H179Z"/>
  </svg>
</span>

<style>
  .brand {
    display: inline-flex;
    align-items: center;
    gap: calc(var(--mark) * .23);
    color: var(--text);
    vertical-align: middle;
    max-width: 100%;
  }
  img {
    display: block;
    flex-shrink: 0;
  }
  svg {
    display: block;
    width: calc(var(--mark) * 3);
    min-width: 0;
  }
</style>
