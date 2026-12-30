<script lang="ts" module>
  import { api } from './api'

  const icons = new Map<string, Promise<string | null>>()

  function load(app: string) {
    const icon = icons.get(app) ?? api.appIcon(app).catch(() => null)
    icons.set(app, icon)
    return icon
  }
</script>

<script lang="ts">
  let { app, size = 28 }: { app: string | null; size?: number } = $props()
</script>

<span style:width="{size}px" style:height="{size}px">
  {#await app ? load(app) : null then src}
    {#if src}
      <img {src} alt="" width={size} height={size} />
    {:else}
      <svg
        aria-hidden="true"
        width={size}
        height={size}
        viewBox="0 0 30 30"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      >
        <path d="M6 6h7v7H6zM17 6h7v7h-7zM6 17h7v7H6zM17 17h7v7h-7z" />
      </svg>
    {/if}
  {/await}
</span>

<style>
  /* La place est réservée pendant le chargement de l'icône. */
  span {
    display: block;
    flex: none;
    color: var(--mute);
  }
  img,
  svg {
    display: block;
  }
</style>
