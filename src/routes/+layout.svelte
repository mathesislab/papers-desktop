<script lang="ts">
  // Every page: an internal error of the app (a panic, papers-guard) said in a dialog by the page in view, once for
  // each message, one dialog at a time; the others hidden. It is logged with where it happened. Those of the start,
  // before any page listened, are taken by the first page in view (untold_errors).
  import { onMount, type Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { message } from "@tauri-apps/plugin-dialog";

  let { children }: { children: Snippet } = $props();

  onMount(() => {
    const said = new Set<string>();
    let open = false;
    const inView = () => document.visibilityState === "visible";
    const say = async (what: string) => {
      if (open || said.has(what)) return;
      said.add(what);
      open = true;
      await message(`Something went wrong inside Papers: ${what}`, { title: "Internal error", kind: "error" }).catch(() => {});
      open = false;
    };
    // taken only by a page whose window is shown: WebKit says a hidden window's page is in view too
    const untold = async () => {
      if (!inView() || !(await getCurrentWindow().isVisible().catch(() => false))) return;
      void invoke<string[]>("untold_errors").then((all) => all.forEach(say), () => {});
    };
    const unlisten = listen<string>("internal-error", (e) => {
      if (inView()) void say(e.payload);
    });
    // listening first: a panic after the untold are taken is told to this page
    void unlisten.then(untold);
    document.addEventListener("visibilitychange", untold);
    window.addEventListener("focus", untold);
    return () => {
      document.removeEventListener("visibilitychange", untold);
      window.removeEventListener("focus", untold);
      void unlisten.then((f) => f());
    };
  });
</script>

{@render children()}
