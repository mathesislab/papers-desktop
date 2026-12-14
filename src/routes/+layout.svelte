<script lang="ts">
  // Every page: an internal error of the app (a panic, papers-guard) said in a dialog by the page in view, once for
  // each message, one dialog at a time; the others hidden. It is logged with where it happened.
  import { onMount, type Snippet } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { message } from "@tauri-apps/plugin-dialog";

  let { children }: { children: Snippet } = $props();

  onMount(() => {
    const said = new Set<string>();
    let open = false;
    const unlisten = listen<string>("internal-error", async (e) => {
      if (document.visibilityState !== "visible" || open || said.has(e.payload)) return;
      said.add(e.payload);
      open = true;
      await message(`Something went wrong inside Papers: ${e.payload}`, { title: "Internal error", kind: "error" }).catch(() => {});
      open = false;
    });
    return () => void unlisten.then((f) => f());
  });
</script>

{@render children()}
