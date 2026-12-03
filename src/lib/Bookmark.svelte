<script lang="ts">
  // The mark of a saved search: a bookmark, filled or drawn in outline, in the colour of the text around it.
  let { filled = false, size = 13 }: { filled?: boolean; size?: number } = $props();
</script>

<svg viewBox="0 0 16 16" width={size} height={size} aria-hidden="true">
  <path
    d="M4 1.75h8v12.5l-4-3.25-4 3.25z"
    fill={filled ? "currentColor" : "none"}
    stroke="currentColor"
    stroke-width="1.4"
    stroke-linejoin="round"
  />
</svg>

<style>
  svg {
    display: block;
  }
</style>
