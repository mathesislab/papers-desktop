<script lang="ts">
  // The library tab of the main window: the sidebar, the table of the current set or the paper in front, the
  // details, beside the table or in place of it to read (the window's switch, `beside`); and the sheets and questions
  // of the library. The window (src/routes/main/+page.svelte) keeps the
  // layout, and passes on the commands of the menu and the keys that are the library's.

  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem } from "@tauri-apps/api/menu";
  import { ask, open as choose, save } from "@tauri-apps/plugin-dialog";
  import { onMount, tick, untrack, type Snippet } from "svelte";
  import { commands } from "$lib/commands";
  import { label, mac, matches, type Shortcut } from "$lib/keys";
  import type { Layout, Tab } from "$lib/layout";
  import { afterClose, paperAfterClose, type History, type Place } from "$lib/navigation";
  import { renameTagFilter } from "$lib/query";
  import { foldTag, isStarred, movedTag, sameTag, STARRED } from "$lib/tags";
  import * as cite from "$lib/cite";
  import { copy as copyText } from "$lib/clipboard";
  import Details from "$lib/library/Details.svelte";
  import DeleteSheet from "$lib/library/DeleteSheet.svelte";
  import Add from "$lib/library/Add.svelte";
  import PapersMissing from "$lib/library/PapersMissing.svelte";
  import { Editor } from "$lib/library/editor.svelte";
  import {
    addBibtex,
    attachPdf,
    attachFiles,
    setFiles,
    errorText,
    redo,
    removeEntries,
    renameTag,
    replaceEntry,
    setTags,
    transferEntries,
    undo,
    writeError,
    writers,
  } from "$lib/library/writes";
  import { showRowMenu, type RowActions } from "$lib/library/rowmenu";
  import {
    OPEN_ASK,
    count,
    deletedMessage,
    menuTags,
    openedMessage,
    transferMessage,
  } from "$lib/library/selection";
  import { modalOpen } from "$lib/library/modal.svelte";
  import LookSwitch from "$lib/list/LookSwitch.svelte";
  import { nextAfter, stepped } from "$lib/list/order";
  import { Selection } from "$lib/list/selection.svelte";
  import { rowOf } from "$lib/list/virtual.svelte";
  import { NativeReader } from "$lib/library/native.svelte";
  import { PdfjsReader } from "$lib/library/pdfjs.svelte";
  import ReaderBar from "$lib/library/ReaderBar.svelte";
  import ReaderView from "$lib/library/ReaderView.svelte";
  import Reader from "$lib/list/Reader.svelte";
  import { added as savedAdded, changed, refusal, removed, renamed, sameName } from "$lib/saved";
  import SavedSearches from "$lib/SavedSearches.svelte";
  import SaveSearch from "$lib/SaveSearch.svelte";
  import {
    NO_FILTERS,
    VIEWS,
    chooseLibrary,
    chips,
    currentSet,
    fileName,
    hasTag,
    libraryCounts,
    renameTags,
    restored,
    sameFilters,
    searchOf,
    tabFilters,
    tagCounts,
    toggleTag,
    viewCounts,
    without,
    type Chip,
    type Filters,
    type Lists,
    type View,
  } from "$lib/library/filters";
  import Sidebar from "$lib/library/Sidebar.svelte";
  import OpenPapers from "$lib/library/OpenPapers.svelte";
  import { DROP_NEW, pdfDrag } from "$lib/library/drag.svelte";
  import Splitter from "$lib/library/Splitter.svelte";
  import { COLUMNS, firstDescending, sortText, type Column, type Sort } from "$lib/library/columns";
  import Table, { value } from "$lib/library/Table.svelte";
  import type { Shown } from "$lib/list/columns";
  import { orKept } from "$lib/kept";
  import type {
    AddOptions,
    Added,
    Dated,
    FilesMode,
    Item,
    Opened,
    Row,
    Status,
    TagCount,
    Transferred,
    WriteError,
  } from "$lib/types";

  let {
    layout = $bindable(),
    beside,
    tabs,
    history,
    onshow,
  }: {
    /** the layout of the window, which the library changes and the window keeps; its tab in front says whether the
     *  Library tab (the list) or the Papers tab (the PDFs open), both drawn here, is shown */
    layout: Layout;
    /** the details beside the table (the switch `library-beside`), else a paper is read in place of it */
    beside: boolean;
    /** the switch of the tabs of the window, at the start of the toolbar */
    tabs: Snippet;
    /** the window's back and forward (navigation.ts): where closing the PDF in front goes */
    history: History;
    /** a tab to the front: the Papers tab, a paper opened (from the list, the panel, the Feeds tab); the Library tab,
     *  a paper shown in the library; that seen before the PDF in front, closed */
    onshow: (tab: Tab) => void;
  } = $props();

  /** the paper in front: that of the Papers tab, when it is in front */
  let front = $derived(layout.tab === "papers" ? layout.active : null);

  /** a saved search of the library tab: its filters and the order of the table */
  type Saved = { name: string; filters: Filters; sort: Sort };

  let status = $state<Status>({ state: "loading" });
  let rows = $state<Row[]>([]);
  let tags = $state<TagCount[]>([]);
  /** the tags pinned to the keys 1–9 (index = key − 1); a setting */
  let pinned = $state<(string | null)[]>([]);
  /** the recent papers, the last first */
  let recent = $state<string[]>([]);
  /** the groups of papers that may be the same */
  let duplicates = $state<string[][]>([]);
  /** the papers with the date they came into the library, the newest first */
  let added = $state<Dated[]>([]);
  /** the papers of the views in their order */
  let lists = $derived<Lists>({ recent, added: added.map((d) => d.id), duplicates });
  /** the rows with the date they came into the library, for the Added column */
  let dated = $derived.by(() => {
    const at = new Map(added.map((d) => [d.id, d.added]));
    return at.size ? rows.map((r) => (at.has(r.id) ? { ...r, added: at.get(r.id) } : r)) : rows;
  });

  /** the papers that match the search and the tags of the library tab; none until the first answer */
  let matched = $state<Set<string> | null>(null);
  /** where the table of the library tab is scrolled to, kept while a paper is in front (not state: nothing draws it) */
  const table = { scroll: 0 };
  /** the papers selected, the one in focus: a press on one of several selected keeps them, for a drag */
  const selection = new Selection(true);
  /** the paper in focus read in place of the table (without the details beside) */
  let reading = $state(false);
  let item = $state<Item | null>(null);
  let input = $state<HTMLInputElement>();
  /** papers to install, to write a papers library: the version found, too old */
  let missing = $state<{ version: string | null } | null>(null);
  /** the sheet to add a paper, open: for a PDF to add to the paper `id`, else a new paper; with a PDF to start with, or the chooser of one;
   *  from an item of the Feeds tab, with the paper to fetch (`initial`), and `done`, told what was added when it closes */
  let adding = $state<{
    id: string | null;
    pdf: string | null;
    choose: boolean;
    initial?: { id: string; pdf: boolean };
    done?: (said: string | null) => void;
  } | null>(null);
  let sheet = $state<ReturnType<typeof Add>>();
  /** a PDF is being dragged over the window: onto the paper that would get it (none: a new paper), or onto the sheet */
  let dragging = $state<{ id: string | null; sheet: boolean } | null>(null);
  /** what takes the PDF being dragged: from outside the window, or from the Downloads panel */
  let overlay = $derived(dragging ?? (pdfDrag.target ? { id: pdfDrag.target.id, sheet: false } : null));
  /** what was just done, said for a moment */
  let notice = $state<string | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout>;
  /** papers to delete, being asked about: the question of the sheet */
  let deleting = $state<{ papers: { id: string; key: string; files: string[] }[]; note: string } | null>(null);
  /** the .bib file last written by a delete, copy or move, which Undo takes back until another paper is chosen */
  let lastWrite: string | null = null;
  /** the BibTeX of the paper in the details, being edited */
  const editor = new Editor();
  /** after the paper in front is closed: the place seen before it ("next"), or the library (a setting) */
  let closeTo: "library" | "next" = "next";
  /** the saved searches of the sidebar (a setting): the filters and the order of the table */
  let savedSearches = $state<Saved[]>([]);
  /** the papers each saved search shows, by name */
  let savedCounts = $state<Record<string, number>>({});

  const allShortcut: Shortcut = { key: "a", mod: true };

  const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

  let byId = $derived(new Map(rows.map((r) => [r.id, r])));

  /** the saved search the library tab shows: the same filters, the same order */
  let shownSaved = $derived(
    savedSearches.find((s) => sameFilters(s.filters, layout.library) && sameSort(s.sort, layout.sort))?.name ?? null,
  );

  /** The papers the tags in the details change: the one in front, else the
   *  selection when the focus is in it, else the paper shown. */
  let targets = $derived.by(() => {
    const ids = front ? [front] : selection.focus && selection.selected.has(selection.focus) ? [...selection.selected] : item ? [item.id] : [];
    return ids.map((id) => byId.get(id)).filter((r): r is Row => r !== undefined);
  });

  /** the current set: the papers of the library tab, library × view × tags × search */
  let shown = $derived.by(() => {
    const list = currentSet(dated, matched, layout.library, lists);
    return layout.sort ? sorted(list, layout.sort) : list;
  });

  /** the views, with their numbers within the library chosen */
  let views = $derived.by(() => {
    const counts = viewCounts(rows, lists, layout.library.bibs);
    return VIEWS.map(({ view, name }) => ({ view, name, count: counts[view] }));
  });

  /** the tags of the sidebar, counted within the libraries chosen */
  let sidebarTags = $derived(
    layout.library.bibs.length ? tagCounts(rows.filter((r) => layout.library.bibs.includes(r.bib))) : tags,
  );

  /** the width of the date added where *Recently added* shows it: kept while the window is open, not in the layout */
  let addedWidth = $state(COLUMNS.added.width);

  /** the columns of the table: in *Recently added*, the date added too (last, unless shown already) */
  let columns = $derived(
    layout.library.view === "added" && !layout.columns.some((c) => c.key === "added")
      ? [...layout.columns, { key: "added" as const, width: addedWidth }]
      : layout.columns,
  );

  /** The columns changed in the table: the date added, shown by *Recently added* only, is not kept in the layout. */
  function setColumns(next: Shown<Column>[]) {
    if (columns === layout.columns) {
      layout.columns = next;
      return;
    }
    addedWidth = next.find((c) => c.key === "added")?.width ?? addedWidth;
    layout.columns = next.filter((c) => c.key !== "added");
  }

  /** the filters on, as chips above the table */
  let filterChips = $derived(chips(layout.library));

  let papers = $derived(layout.open.map((id) => byId.get(id)).filter((r): r is Row => r !== undefined));

  /** the PDF of the paper in front */
  let reader = $derived.by(() => {
    const id = front;
    if (!id) return null;
    // PDFKit on macOS, pdf.js elsewhere
    const Kind = mac ? NativeReader : PdfjsReader;
    return untrack(() => new Kind(id, layout.pages[id] ?? 1, (page) => (layout.pages[id] = page)));
  });

  // a modal of the page (the Add sheet, the delete question) has the PDF step aside
  $effect(() => reader?.cover(modalOpen()));

  /** what the search found, next to it */
  let summary = $derived(
    `${shown.length} ${shown.length === 1 ? "paper" : "papers"}` +
      (selection.selected.size ? ` · ${selection.selected.size} selected` : ""),
  );

  /** the .bib files of the library as last read (the status), each with why it could not be read, if not */
  let files = $state<{ bib: string; error: string | null }[]>([]);
  let libraries = $derived(libraryCounts(files, rows));
  /** the .bib files of the library before it was read again, to tell one added since; none before the first read */
  let known: string[] | null = null;
  /** the libraries chosen, when every one has no paper yet (a new .bib) */
  let emptyChosen = $derived.by(() => {
    const chosen = libraries.filter((l) => layout.library.bibs.includes(l.bib));
    return chosen.length && chosen.every((l) => !l.error && !l.count) ? chosen : [];
  });
  /** the libraries chosen (all: none chosen) that could not be read */
  let unreadShown = $derived(libraries.filter((l) => l.error && (!layout.library.bibs.length || layout.library.bibs.includes(l.bib))));

  /** The order from its menu above the list (the simple list has no headers): the library's, or a column's, the
   *  column chosen first as a click on its header sorts it, then ascending or descending. */
  async function sortMenu() {
    const sort = layout.sort;
    const separator = () => PredefinedMenuItem.new({ item: "Separator" });
    const by = (column: Column) =>
      (layout.sort = { column, descending: sort?.column === column ? sort.descending : firstDescending(column) });
    const menu = await Menu.new({
      items: [
        await CheckMenuItem.new({ text: "Library order", checked: !sort, action: () => (layout.sort = null) }),
        await separator(),
        ...(await Promise.all(
          (Object.keys(COLUMNS) as Column[]).map((column) =>
            CheckMenuItem.new({ text: COLUMNS[column].name, checked: sort?.column === column, action: () => by(column) }),
          ),
        )),
        await separator(),
        ...(await Promise.all(
          [false, true].map((descending) =>
            CheckMenuItem.new({
              text: descending ? "Descending" : "Ascending",
              enabled: !!sort,
              checked: sort?.descending === descending,
              action: () => sort && (layout.sort = { ...sort, descending }),
            }),
          ),
        )),
      ],
    });
    await menu.popup();
  }

  /** The rows in the order of a column; the empty values last. */
  function sorted(list: Row[], sort: NonNullable<Sort>): Row[] {
    const empty = (v: string | number | null) => v === null || v === "";
    const sign = sort.descending ? -1 : 1;
    return [...list].sort((a, b) => {
      const [x, y] = [value(a, sort.column), value(b, sort.column)];
      if (empty(x) || empty(y)) return Number(empty(x)) - Number(empty(y));
      return sign * (typeof x === "number" ? x - (y as number) : collator.compare(String(x), String(y)));
    });
  }

  onMount(() => {
    const unlisten = [
      listen<Status>("status", (e) => {
        status = e.payload;
        // the library read, or emptied: its last .bib taken out
        if (status.state === "ready" || status.state === "no-library") loadLibrary();
      }),
      // papers opened from the panel meanwhile, settings changed
      getCurrentWindow().onFocusChanged(({ payload: focused }) => {
        if (focused) refresh();
      }),
      // papers dated: the first time a library is read, its history takes a moment
      listen("added", async () => (added = await invoke<Dated[]>("added"))),
      // ⌘I in the panel
      listen<string>("open", (e) => openPaper(e.payload)),
      // a PDF dropped on the window
      getCurrentWebview().onDragDropEvent((e) => drag(e.payload)),
    ];
    return () => unlisten.forEach((u) => u.then((f) => f()));
  });

  /** The library as the window opens, once its layout is loaded: the papers, the settings, the paper to open with
   *  the window ("library#ID"). */
  export async function load() {
    status = await invoke<Status>("status");
    if (status.state === "ready") await loadLibrary();
    await refresh();
    if (location.hash) openPaper(decodeURIComponent(location.hash.slice(1)));
  }

  /** The search field has the keys, unless a paper is in front. */
  export function focusSearch() {
    if (!front) input?.focus();
  }

  async function refresh() {
    recent = await invoke<string[]>("recent");
    const { settings } = await invoke<{
      settings: {
        after_close: "library" | "next";
        pinned_tags: (string | null)[];
        saved_searches: { name: string; filters: Partial<Filters> | null; sort: unknown }[];
      };
    }>("get_settings");
    closeTo = settings.after_close;
    pinned = settings.pinned_tags;
    savedSearches = settings.saved_searches.map((s) => ({ name: s.name, filters: restored(s.filters), sort: sortOf(s.sort) }));
  }

  /** A sort as saved: a column of the table and a direction; else none. */
  function sortOf(saved: unknown): Sort {
    const sort = saved as Sort;
    return sort && typeof sort === "object" && sort.column in COLUMNS && typeof sort.descending === "boolean" ? sort : null;
  }

  const sameSort = (a: Sort, b: Sort) => a?.column === b?.column && !!a?.descending === !!b?.descending;

  /** The saved searches changed: kept in the settings. */
  async function keepSaved(list: Saved[]) {
    try {
      await invoke("set_saved_searches", { searches: $state.snapshot(list) });
      savedSearches = list;
    } catch (err) {
      say(String(err));
    }
  }

  /** What the library tab shows, as a saved search. */
  const currentSaved = (name: string): Saved => ({ name, filters: $state.snapshot(layout.library), sort: $state.snapshot(layout.sort) });

  /** A saved search shown: its filters and order in place of the library tab's (a .bib no longer there dropped). */
  function applySaved(name: string) {
    const search = savedSearches.find((s) => sameName(s.name, name));
    if (!search) return;
    layout.library = restored(search.filters, libraries.map((l) => l.bib));
    layout.sort = search.sort;
    showLibrary();
  }

  let countsAsked = 0;

  // the counts of the saved searches: each set as the library tab makes it (the core's answer, the lists of the
  // views); again when the library or the searches change
  $effect(() => {
    const [list, all, views] = [savedSearches, rows, lists];
    const n = ++countsAsked;
    const counted = list.map(async (s) => {
      const ids = await invoke<string[]>("matching", { query: searchOf(s.filters) });
      return [s.name, currentSet(all, new Set(ids), s.filters, views).length] as const;
    });
    Promise.all(counted)
      .then((pairs) => n === countsAsked && (savedCounts = Object.fromEntries(pairs)))
      .catch(() => {});
  });

  /** Pin tags to the keys, kept in the settings. */
  async function savePinned(tags: (string | null)[]) {
    while (tags.length && tags[tags.length - 1] === null) tags = tags.slice(0, -1);
    try {
      await invoke("set_pinned_tags", { tags });
      pinned = tags;
    } catch (err) {
      say(String(err));
    }
  }

  /** Pin a tag to the key of a slot, in place of the one there; or unpin it. */
  function pin(tag: string, slot: number | null) {
    const next = Array.from({ length: 9 }, (_, i) => pinned[i] ?? null).map((t) => (t && sameTag(t, tag) ? null : t));
    if (slot !== null) next[slot] = tag;
    savePinned(next);
  }

  /** Unfold a parent tag in the sidebar, or fold it. */
  function fold(tag: string, open: boolean) {
    const rest = layout.openTags.filter((t) => t !== foldTag(tag));
    layout.openTags = open ? [...rest, foldTag(tag)] : rest;
  }

  /** Rename a tag in the library, and the tags under it; the filters of the search, the keys they are pinned to
   *  and the parents unfolded follow. */
  async function rename(tag: string, name: string) {
    if (!(await write(() => renameTag(tag, name)))) return;
    layout.library.query = renameTagFilter(layout.library.query, tag, name);
    layout.library.tags = renameTags(layout.library.tags, tag, name);
    layout.openTags = layout.openTags.map((t) => foldTag(movedTag(t, tag, name)));
    const next = pinned.map((t) => t && movedTag(t, tag, name));
    // renamed to a tag pinned already: it keeps the first key
    const kept = next.map((t, i) => (t && next.findIndex((u) => u && sameTag(u, t)) < i ? null : t));
    if (kept.some((t, i) => t !== (pinned[i] ?? null))) await savePinned(kept);
  }

  /** The key of a pinned tag: the tag on the selected papers, else the one in focus; off
   *  when they all have it. */
  async function togglePinned(slot: number) {
    const tag = pinned[slot];
    const ids = selection.selected.size ? [...selection.selected] : selection.focus ? [selection.focus] : [];
    if (!tag || !ids.length) return;
    await setTagOn(tag, ids, !ids.every((id) => byId.get(id)?.tags.some((t) => sameTag(t, tag))));
  }

  /** A tag on papers, or off them, said in `words` (what is done to the papers). */
  async function setTagOn(tag: string, ids: string[], on: boolean, words = { on: `Added ${tag} to`, off: `Removed ${tag} from` }) {
    if (on) {
      const lacking = ids.filter((id) => !byId.get(id)?.tags.some((t) => sameTag(t, tag)));
      if (lacking.length && (await write(() => setTags(lacking, [tag])))) say(`${words.on} ${count(lacking.length)}`);
    } else if (await write(() => setTags(ids, [], [tag]))) {
      say(`${words.off} ${count(ids.length)}`);
    }
  }

  /** the tag of a paper starred, as the library spells it */
  let starTag = $derived(tags.find((t) => sameTag(t.tag, STARRED))?.tag ?? STARRED);

  /** The star on papers, unless they all have it: then off them. */
  function star(ids: string[]) {
    const on = !ids.every((id) => isStarred(byId.get(id)?.tags ?? []));
    setTagOn(starTag, ids, on, { on: "Starred", off: "Unstarred" });
  }

  /** The library, at start and when its files change. */
  async function loadLibrary() {
    // a part that fails keeps what it had, the others come
    [rows, tags, recent, duplicates, added] = await Promise.all([
      orKept(invoke<Row[]>("rows"), rows),
      orKept(invoke<TagCount[]>("tags"), tags),
      orKept(invoke<string[]>("recent"), recent),
      orKept(invoke<string[][]>("duplicates"), duplicates),
      orKept(invoke<Dated[]>("added"), added),
    ]);
    files = status.state === "ready" ? status.libraries : [];
    // the library tab keeps the .bib files still there (with no paper too); the selection and the tabs, the papers
    const there = (bib: string) => files.some((f) => f.bib === bib);
    if (layout.library.bibs.some((b) => !there(b))) layout.library.bibs = layout.library.bibs.filter(there);
    // a .bib added since (the settings, the welcome window, Locate…): chosen among several, and said
    const fresh = known ? libraryCounts(files, rows).filter((l) => !known!.includes(l.bib)) : [];
    known = files.map((f) => f.bib);
    if (fresh.length) {
      if (files.length > 1) layout.library.bibs = fresh.map((l) => l.bib);
      say(`Added ${fresh.map(addedText).join(", ")}`);
    }
    selection.prune(byId.keys());
    const gone = layout.open.filter((id) => !byId.has(id));
    if (gone.length) closePapers(gone);
    if (editor.id && !byId.has(editor.id)) editor.stop();
    await search(searchOf(layout.library));
  }

  let searches = 0;

  async function search(q: string) {
    const n = ++searches;
    const ids = await invoke<string[]>("matching", { query: q });
    if (n === searches) matched = new Set(ids);
  }

  $effect(() => {
    search(searchOf(layout.library));
  });

  // another set (a search, a tag, a view, a library): the table shows it, not the paper read in place of it
  $effect(() => {
    filterChips;
    untrack(() => (reading = false));
  });

  // the details of the paper in front, else of the one in focus; again
  // when the library reloads
  $effect(() => {
    const id = front ?? selection.focus;
    rows;
    if (!id) {
      item = null;
      return;
    }
    let live = true;
    invoke<Item>("item", { id })
      .then((it) => live && (item = it))
      .catch(() => live && (item = null));
    return () => {
      live = false;
    };
  });

  async function select(id: string, e: MouseEvent) {
    if (e.button !== 0 || !(await leave(id))) return;
    lastWrite = null;
    selection.click(id, e, listed());
  }

  /** A double-click, Enter: the details of the paper in focus, beside the table (the pane shown), or it read in
   *  place of the table. */
  function showDetails() {
    if (beside) layout.showDetails = true;
    else if (selection.focus) reading = true;
  }

  /** the row of the paper read in place of the table */
  let readRow = $derived(reading && !beside && !front && selection.focus ? byId.get(selection.focus) : undefined);

  /** The papers of `ids` that are in the table, in its order. */
  function ordered(ids: Iterable<string>): string[] {
    const set = new Set(ids);
    return shown.filter((r) => set.has(r.id)).map((r) => r.id);
  }

  /** the ids of the table, in its order */
  const listed = () => shown.map((r) => r.id);

  /** Move the focus by some rows, or to the first or last; extending the
   *  selection, or not. A BibTeX being edited asks first. */
  async function move(to: number | "first" | "last", extend: boolean) {
    const ids = listed();
    const next = stepped(ids, selection.focus, to);
    if (next === null || !(await leave(next))) return;
    lastWrite = null;
    selection.move(ids, to, extend);
  }

  /** The paper in a tab, unless it has no file (its
   *  web page then opens in the browser). */
  async function open(id: string) {
    if (byId.get(id)?.file === "none") {
      await invoke("open", { id });
      recent = await invoke<string[]>("recent");
    } else {
      openPaper(id);
    }
  }

  /** Whether to go on with an action on several papers: above `OPEN_ASK` it asks first. */
  async function confirmMany(n: number, question: string, button: string): Promise<boolean> {
    return n <= OPEN_ASK || (await ask(question, { title: button, okLabel: button, cancelLabel: "Cancel" }));
  }

  /** Space, Open: the papers each in a tab (above 5, after asking); one without a file opens its web
   *  page in the browser. The first in front. */
  async function openMany(ids: string[]) {
    if (!ids.length || !(await confirmMany(ids.length, `Open ${count(ids.length)}?`, "Open"))) return;
    const tabs = ids.filter((id) => byId.get(id)?.file !== "none");
    if (tabs.length) await openPapers(tabs);
    let failed = 0;
    for (const id of ids.filter((id) => !tabs.includes(id))) {
      try {
        await invoke("open", { id });
      } catch {
        failed++;
      }
    }
    if (tabs.length < ids.length) recent = await invoke<string[]>("recent");
    if (failed) say(`${count(failed)} without a file, DOI or URL`);
  }

  /** The PDFs of papers in the app that opens PDFs: Preview on macOS, else the default one. */
  async function openExternal(ids: string[]) {
    if (!(await confirmMany(ids.length, `Open ${count(ids.length)} outside the app?`, "Open"))) return;
    try {
      say(openedMessage(await invoke<Opened>("open_pdfs", { ids, preview: mac })));
      recent = await invoke<string[]>("recent");
    } catch (err) {
      say(String(err));
    }
  }

  /** The files of papers shown in the file manager. */
  async function revealMany(ids: string[]) {
    const found = ids.filter((id) => byId.get(id)?.file === "found");
    if (!(await confirmMany(found.length, `Show ${count(found.length)} in the ${mac ? "Finder" : "file manager"}?`, "Show"))) return;
    try {
      for (const id of found) await invoke("reveal", { id });
    } catch (err) {
      say(String(err));
    }
  }

  /** The web page of the DOI of papers. */
  async function openDois(ids: string[]) {
    const dois = ids.filter((id) => byId.get(id)?.doi);
    if (!(await confirmMany(dois.length, `Open ${dois.length} DOI pages?`, "Open"))) return;
    try {
      for (const id of dois) await invoke("open_link", { id });
    } catch (err) {
      say(String(err));
    }
  }

  /** The keys, or the BibTeX, of papers on the clipboard. */
  async function copyMany(ids: string[], format: "pandoc" | "bibtex") {
    try {
      const text = await invoke<string>("copy_many", { ids, format });
      say(
        format === "bibtex"
          ? `Copied the BibTeX of ${count(ids.length)}`
          : `Copied ${text.length > 50 ? text.slice(0, 50) + "…" : text}`,
      );
    } catch (err) {
      say(String(err));
    }
  }

  /** The citations of papers on the clipboard, one to a line. */
  async function copyCitations(ids: string[]) {
    try {
      await copyCited(ids);
      say(`Copied ${count(ids.length, "citation")}`);
    } catch (err) {
      say(String(err));
    }
  }

  /** The citations of papers on the clipboard, one to a line; a failure thrown. */
  async function copyCited(ids: string[]) {
    const parts = await Promise.all(ids.map(async (id) => cite.toCopy(await cite.citation(id))));
    await copyText(ids[0], { text: parts.map((p) => p.text).join("\n"), html: parts.map((p) => p.html).join("<br>") });
  }

  /** a copy just made by Cite or its ▾: Cite says ✓ for a moment */
  let citeCopied = $state(false);
  let citeTimer: ReturnType<typeof setTimeout> | undefined;

  /** A copy of the Papers tab (Cite, its ▾): ✓ on Cite when made, the failure said. */
  async function citeCopy(copy: () => Promise<unknown>) {
    try {
      await copy();
      citeCopied = true;
      clearTimeout(citeTimer);
      citeTimer = setTimeout(() => (citeCopied = false), 1500);
    } catch (err) {
      say(String(err));
    }
  }

  /** Cite ▾ of the Papers tab: the other ways to copy the paper in front. */
  async function citeMenu(id: string) {
    const row = byId.get(id);
    const copyAs = (format: "key" | "pandoc" | "latex" | "bibtex") => () => citeCopy(() => invoke<string>("copy", { id, format }));
    const items = [
      await MenuItem.new({ text: `Citation (${await cite.styleName()})`, action: () => citeCopy(() => copyCited([id])) }),
      await PredefinedMenuItem.new({ item: "Separator" }),
      await MenuItem.new({ text: "Key", action: copyAs("key") }),
      await MenuItem.new({ text: "[@key]", action: copyAs("pandoc") }),
      await MenuItem.new({ text: "\\cite{key}", action: copyAs("latex") }),
      await MenuItem.new({ text: "BibTeX", action: copyAs("bibtex") }),
      ...(row?.doi
        ? [
            await MenuItem.new({
              text: "DOI Link",
              action: () => {
                const link = `https://doi.org/${row.doi}`;
                return citeCopy(() => copyText(id, { text: link, html: `<a href="${link}">${link}</a>` }));
              },
            }),
          ]
        : []),
    ];
    await (await Menu.new({ items })).popup();
  }

  /** One paper alone selected, with the details shown. Whether it was: a BibTeX being edited asks first. */
  async function showOnly(id: string): Promise<boolean> {
    if (!(await leave(id))) return false;
    selection.only(id);
    showDetails();
    await tick();
    return true;
  }

  /** Edit BibTeX of the menu: the paper selected, its BibTeX in the details to edit. */
  async function editBibtex(id: string) {
    if (await showOnly(id)) await edit(id);
  }

  /** Edit tags… of the menu: the papers selected, the field of the tags in the details open. */
  async function editTags(ids: string[]) {
    showDetails();
    selection.selected = new Set(ids);
    if (!selection.focus || !ids.includes(selection.focus)) selection.focus = ids[0];
    await tick();
    document.querySelector<HTMLButtonElement>("button[data-add-tag]")?.click();
  }

  /** Papers copied to another .bib file, or moved: what it did said, and after a move the next paper selected. */
  async function transfer(ids: string[], bib: string, move: boolean) {
    let done: Transferred | undefined;
    if (!(await write(async () => (done = await transferEntries(ids, bib, move)))) || !done) return;
    say(transferMessage(done, bib, move));
    const added = done.added;
    const moved = move ? ids.filter((id) => added.includes(byId.get(id)?.key ?? "")) : [];
    const sources = new Set(moved.map((id) => byId.get(id)?.bib));
    lastWrite = move ? (sources.size === 1 ? ([...sources][0] ?? null) : null) : bib;
    if (moved.length) selection.only(nextAfter(listed(), new Set(moved)));
  }

  /** Delete… of the menu, ⌘⌫: the question first, which of their files to delete too. */
  async function askDelete(ids: string[]) {
    if (!ids.length) return;
    if (editor.id && ids.includes(editor.id) && !(await leave(null))) return;
    const kinds = new Map((await writers()).map((w) => [w.bib, w.kind]));
    const bibs = new Set(ids.map((id) => byId.get(id)?.bib ?? ""));
    const plain = [...bibs].some((b) => kinds.get(b) === "native");
    const papers = [...bibs].some((b) => kinds.get(b) !== "native");
    const note =
      papers && plain
        ? "In a papers library papers keeps the files in its history, so that Undo brings them back; those of a plain .bib go to the Trash."
        : papers
          ? "papers keeps them in its history, so that Undo brings them back."
          : "They go to the Trash.";
    const items = await Promise.all(ids.map((id) => invoke<Item>("item", { id })));
    deleting = { papers: items.map((it) => ({ id: it.id, key: it.key, files: it.files })), note };
  }

  /** The papers of the question deleted with the files chosen, then the next row selected. */
  async function doDelete(files: string[]) {
    if (!deleting) return;
    const ids = deleting.papers.map((p) => p.id);
    deleting = null;
    const next = nextAfter(listed(), new Set(ids));
    const bibs = new Set(ids.map((id) => byId.get(id)?.bib));
    if (!(await write(() => removeEntries(ids, files)))) return;
    say(deletedMessage(ids.length, files.length));
    lastWrite = bibs.size === 1 ? ([...bibs][0] ?? null) : null;
    selection.only(next);
  }

  /** Right-click on a row: the papers selected when it is one of them, else that paper alone. */
  async function rowMenu(id: string, _e: MouseEvent) {
    if (!selection.selected.has(id)) {
      if (!(await leave(id))) return;
      selection.only(id);
      lastWrite = null;
    }
    const picked = ordered(selection.selected)
      .map((i) => byId.get(i))
      .filter((r): r is Row => r !== undefined);
    if (!picked.length) return;
    const bibs = (await writers()).map((w) => w.bib);
    await showRowMenu(picked, bibs, menuTags(pinned, tags), rowActions);
  }

  const rowActions: RowActions = {
    open: openMany,
    external: openExternal,
    reveal: revealMany,
    doi: openDois,
    copyKeys: (ids) => copyMany(ids, "pandoc"),
    copyBibtex: (ids) => copyMany(ids, "bibtex"),
    copyCitation: copyCitations,
    edit: editBibtex,
    tag: setTagOn,
    star,
    editTags,
    addPdf,
    transfer,
    exportBib,
    remove: askDelete,
  };

  /** the one library the library tab shows; none with all or several */
  let onlyLibrary = $derived(layout.library.bibs.length === 1 ? layout.library.bibs[0] : null);

  /** ⌘Z, ⌘⇧Z out of a field: the last change of the .bib of the paper shown (of the one the app wrote last, after a
   *  delete, copy or move), else of the library tab's when it shows one, else the only one. */
  export async function stepLibrary(back: boolean) {
    const bib = lastWrite ?? byId.get(front ?? selection.focus ?? "")?.bib ?? onlyLibrary ?? (libraries.length === 1 ? libraries[0].bib : null);
    if (!bib) return say("Choose a paper or a library to " + (back ? "undo" : "redo") + " in");
    if (await write(() => (back ? undo(bib) : redo(bib)))) say(`${back ? "Undid" : "Redid"} the last change of ${fileName(bib)}`);
  }

  /** Papers in tabs, those not open yet after the ones open; `front` (the first, by default) comes to the front. */
  async function openPapers(ids: string[], front = ids[0]) {
    if (!ids.length || !(await leave(front))) return;
    layout.open = [...layout.open, ...ids.filter((id, i) => !layout.open.includes(id) && ids.indexOf(id) === i)];
    toFront(front);
    Promise.all(ids.map((id) => invoke("opened", { id }))).then(refresh);
  }

  const openPaper = (id: string) => openPapers([id]);

  /** File → Export…: the papers selected, unless all or none are; then those shown. */
  function exportTargets(): string[] {
    const picked = ordered(selection.selected);
    return picked.length && picked.length < shown.length ? picked : shown.map((r) => r.id);
  }

  /** The papers in a .bib file of their own, e.g. a manuscript's references. */
  async function exportBib(ids: string[]) {
    const path = await save({
      title: "Export as a .bib file",
      defaultPath: "references.bib",
      filters: [{ name: "BibTeX", extensions: ["bib"] }],
    });
    if (!path) return;
    try {
      const count = await invoke<number>("export_bib", { ids, path });
      say(`Exported ${count} ${count === 1 ? "paper" : "papers"} to ${path.split(/[\\/]/).pop()}`);
    } catch (err) {
      say(String(err));
    }
  }

  /** Run a write: its error said (by `fail`: as a notice), or how to install
   *  papers when a papers library cannot be written without it. The library
   *  is read again after a write (a "status" event). Whether it was written. */
  async function write(action: () => Promise<unknown>, fail = (error: WriteError) => say(error.message)): Promise<boolean> {
    try {
      await action();
      return true;
    } catch (e) {
      const error = writeError(e);
      if (error.kind === "papers-missing") {
        const found = (await writers()).find((w) => w.kind === "papers-missing");
        missing = { version: found?.version ?? null };
      } else {
        fail(error);
      }
      return false;
    }
  }

  /** The paper selected, in the library tab, with its details (unless `details` is off: Show in Library of the
   *  Papers tab, the row alone): the filters are taken off if they hide it. */
  async function show(id: string, details = true) {
    await loadLibrary();
    if (!shown.some((r) => r.id === id)) {
      layout.library = restored(null);
      // the filters changed: the paper read in place let go first (an effect), then this one shown
      await tick();
    }
    selection.only(id);
    if (details) showDetails();
    showLibrary();
  }

  /** A PDF dragged over the window or dropped on it: it opens the sheet, to add the paper it is of; dropped on the
   *  empty preview of a paper in the details, to add it to that paper; on the open sheet, it is the sheet's PDF. */
  function drag(e: DragDropEvent) {
    if (e.type === "leave") {
      dragging = null;
      return;
    }
    const ratio = window.devicePixelRatio;
    const under = document.elementFromPoint(e.position.x / ratio, e.position.y / ratio);
    const id = under?.closest<HTMLElement>("[data-drop-pdf]")?.dataset.dropPdf ?? null;
    if (e.type !== "drop") {
      dragging = { id, sheet: adding !== null };
      return;
    }
    dragging = null;
    const pdfs = e.paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
    if (!pdfs.length) return say("Not a PDF");
    if (pdfs.length > 1) say("One PDF at a time: the first is used");
    if (sheet && adding) sheet.setPdf(pdfs[0]);
    else adding = { id, pdf: pdfs[0], choose: false };
  }

  /** The sheet, to add a PDF to a paper: with the chooser of the PDF open. */
  function addPdf(id: string) {
    adding = { id, pdf: null, choose: true };
  }

  /** The papers of BibTeX added to a .bib file. Then the sheet closes, and
   *  the first paper added (else the first that was there) is selected, in
   *  the library tab (see `show`); from the Feeds tab, which stays in front,
   *  the sheet's `done` is told instead. */
  async function addPapers(bib: string, text: string, options: AddOptions, fail: (message: string) => void): Promise<boolean> {
    let added: Added | undefined;
    if (!(await write(async () => (added = await addBibtex(bib, text, options)), (error) => fail(errorText(error)))) || !added)
      return false;
    const done = adding?.done;
    adding = null;
    const n = added.added.length;
    const said = n
      ? `Added ${n} ${n === 1 ? "paper" : "papers"}` + (added.existing.length ? `, ${added.existing.length} already there` : "")
      : added.existing.length
        ? `Already in the library: ${added.existing.join(", ")}`
        : "Nothing added";
    if (done) {
      done(said);
      return true;
    }
    const keys = added.added.length ? added.added : added.existing;
    const [id] = await invoke<string[]>("ids_of", { bib, keys });
    if (id) await show(id);
    say(said);
    return true;
  }

  /** A paper changed: its entry takes `text` (the values chosen of an entry that is the same paper, or the changes
   *  of the edit), then the PDF is added to it, if there is one (in place of `replace`, a file of it that is gone). Then the sheet closes and the paper is shown. */
  async function changePaper(
    id: string,
    text: string | null,
    pdf: string | null,
    files: FilesMode | null,
    replace: string | null,
    fail: (message: string) => void,
  ): Promise<boolean> {
    const change = () => (pdf ? attachPdf(id, text, pdf, files, replace) : replaceEntry(id, text ?? ""));
    if (!(await write(change, (error) => fail(errorText(error))))) return false;
    const done = adding?.done;
    adding = null;
    const key = byId.get(id)?.key ?? id;
    const said = pdf ? `Added the PDF to ${key}` : `Merged into ${key}`;
    if (done) {
      done(said);
      return true;
    }
    await show(id);
    say(said);
    return true;
  }

  /** A paper of the library, from the link of the sheet that says an entry is the same paper. */
  async function showPaper(id: string) {
    closeSheet();
    await show(id);
  }

  /** The sheet closed without adding. */
  function closeSheet() {
    adding?.done?.(null);
    adding = null;
  }

  /** The .bib a paper is added to, unless the user chooses another in the sheet: here (`own`), that of the paper in
   *  focus; else, from the Feeds or Search tab, or without one, the library chosen in the sidebar; none: the main
   *  library (Add). */
  const addTo = (own: boolean) => (own && selection.focus ? byId.get(selection.focus)?.bib : null) ?? layout.library.bibs[0] ?? null;

  /** The sheet, for an item of the Feeds tab: its DOI (or arXiv id) fetched at once, its free PDF looked for or
   *  not (`pdf`). The Feeds tab stays in front: the answer is what was added, said (none: the sheet was closed). */
  export function addFrom(initial: { id: string; pdf: boolean }): Promise<string | null> {
    closeSheet();
    return new Promise((done) => (adding = { id: null, pdf: null, choose: false, initial, done }));
  }

  /** A paper of the library, selected in the library tab with its details: from the Feeds tab, an item in it. */
  export function showEntry(id: string) {
    return show(id);
  }

  /** A place of the window's history (navigation.ts): the PDF of a paper open in the Papers tab, or the list (none).
   *  Whether it is shown: a BibTeX being edited asks first. */
  export async function showPlace(paper: string | null): Promise<boolean> {
    if (!(await leave(paper ?? selection.focus))) return false;
    toFront(paper);
    return true;
  }

  /** The title of a paper of the library, by its id. */
  export const titleOf = (id: string): string | undefined => byId.get(id)?.title;

  /** A paper of the library opened, from the Feeds and Search tabs: its PDF in a tab of the library, else its web
   *  page. */
  export function openEntry(id: string) {
    return open(id);
  }

  /** The .bib file of a paper, by its name, when the library has several: what the Feeds and Search tabs say it is
   *  in; none: it has one (or the paper is not in it). */
  export function libraryOf(id: string): string | null {
    const bib = libraries.length > 1 ? byId.get(id)?.bib : undefined;
    return bib ? fileName(bib) : null;
  }

  function say(text: string) {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = null), 4000);
  }

  /** A view to the front: a paper (its PDF, in the Papers tab), or the list (null, the Library tab). */
  function toFront(view: string | null) {
    if (view !== null) layout.active = view;
    onshow(view === null ? "library" : "papers");
  }

  /** Where the window goes once the papers `ids` are closed, `id` (the one in front) among them: the PDF above it,
   *  else below; with none left, the place seen before (the list, the Feeds or Search tab); or the list (the
   *  setting). */
  function placeAfter(ids: string[], id: string): Place {
    return closeTo === "library" ? { tab: "library", paper: null } : afterClose(history, layout.open, ids, id);
  }

  /** Papers closed, or gone from the library: their tabs and pages go. The Papers tab keeps in front the paper
   *  above the one it had, if closed, else below; if one closed was in front, `placeAfter` comes there. */
  function closePapers(ids: string[]) {
    const next = front !== null && ids.includes(front) ? placeAfter(ids, front) : null;
    const active = layout.active;
    if (active !== null && ids.includes(active)) layout.active = paperAfterClose(layout.open, ids, active);
    layout.open = layout.open.filter((id) => !ids.includes(id));
    for (const id of ids) delete layout.pages[id];
    if (next === null) return;
    if (next.paper !== null) layout.active = next.paper;
    onshow(next.tab);
  }

  /** A paper closed: its ×, Close PDF, ⌘W. */
  async function closePaper(id: string) {
    const next = front === id ? placeAfter([id], id).paper : front;
    // the edit of the paper goes with its tab
    if (!(await leave(editor.id === id ? null : (next ?? selection.focus)))) return;
    closePapers([id]);
  }

  /** ⌘W: the paper in front, else the window. */
  async function closeActive() {
    if (front) closePaper(front);
    else closeWindow();
  }

  /** ⌘W with no paper in front: the window closes, after asking about the BibTeX edited if it has changes. */
  export async function closeWindow() {
    if (await leave(null)) getCurrentWindow().close();
  }

  /** The Library tab to the front, its search field with the keys. */
  async function showLibrary() {
    if (!(await leave(selection.focus))) return;
    toFront(null);
    tick().then(() => input?.focus());
  }

  /** Whether to go on to show another paper (none: no paper) than the one edited, which is left: after asking
   *  when its BibTeX has changes. */
  async function leave(next: string | null): Promise<boolean> {
    const id = editor.id;
    if (id === null || id === next) return true;
    if (editor.changed) {
      const message = `Discard the changes to ${byId.get(id)?.key ?? id}?`;
      if (!(await ask(message, { title: "Edit", kind: "warning", okLabel: "Discard", cancelLabel: "Keep editing" }))) return false;
    }
    editor.stop();
    return true;
  }

  /** Edit the BibTeX of the paper in the details. */
  async function edit(id: string) {
    try {
      await editor.start(id);
    } catch (err) {
      say(String(err));
    }
  }

  /** ⌘S in the editor: the entry replaced in its .bib file; a refusal stays under the editor, with its text. */
  async function saveEdit() {
    const id = editor.id;
    if (id === null || !editor.changed || editor.saving) return;
    editor.saving = true;
    editor.error = null;
    const saved = await write(() => replaceEntry(id, editor.text), (error) => editor.fail(error));
    editor.saving = false;
    if (!saved) return;
    editor.stop();
    say(`Saved ${byId.get(id)?.key ?? id}`);
  }

  /** A command of the library, from the menu of the app or its keys (the window has the others). */
  export function command(name: string) {
    switch (name) {
      case "close":
        return closeActive();
      case "add":
        adding = { id: null, pdf: null, choose: false };
        return;
      case "find":
        return reader ? reader.focusFind() : input?.select();
      case "library":
        return showLibrary();
      case "papers":
        return layout.active && activate(layout.active);
      case "export":
        return exportBib(exportTargets());
      case "next-tab":
      case "show-next-tab":
        return cycle(1);
      case "previous-tab":
      case "show-previous-tab":
        return cycle(-1);
    }
  }

  /** ⌘+, ⌘-, ⌘0: the zoom of the PDF in front. Whether there is one: else the keys set the text size. */
  export function zoom(step: number): boolean {
    reader?.zoom(step);
    return reader !== null;
  }

  /** Whether the question before a delete is open: it has the keys. */
  export const asking = () => deleting !== null;

  /** A key of the window that is no command: a paper in front has the keys of its reader (Esc out of a field closes
   *  it), the editor of BibTeX its own; else they are the library's. */
  export function key(e: KeyboardEvent) {
    const field = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
    if (front) {
      if (e.key === "Escape" && !field && !e.defaultPrevented) {
        e.preventDefault();
        closePaper(front);
      }
      return;
    }
    if (!(e.target instanceof HTMLTextAreaElement)) libraryKey(e);
  }

  /** the rows a page key moves: about those in view, as high as the list's look has them */
  const pageRows = () => Math.max(1, Math.floor((window.innerHeight - 120) / rowOf(layout.look)));

  /** The keys of the library: / to search, ⌘⌫ clears the search in its field and deletes the papers selected
   *  elsewhere (after asking), the arrows, the page keys, Home
   *  and End move (shift extends the selection), Enter (as a double-click) shows the details, Space opens the PDFs,
   *  Esc leaves the search field or the paper read, then selects nothing, then clears the search and the filters, 1–9 toggle the tag pinned to the key, s the star. */
  function libraryKey(e: KeyboardEvent) {
    const typing = e.target instanceof HTMLInputElement;
    const mod = mac ? e.metaKey : e.ctrlKey;
    const go = (to: number | "first" | "last") => {
      e.preventDefault();
      move(to, e.shiftKey);
    };
    if (e.key === "/" && !typing) {
      e.preventDefault();
      input?.select();
    } else if (e.key === "ArrowDown") {
      go(mod ? "last" : 1);
    } else if (e.key === "ArrowUp") {
      go(mod ? "first" : -1);
    } else if (e.key === "PageDown") {
      go(pageRows());
    } else if (e.key === "PageUp") {
      go(-pageRows());
    } else if (e.key === "Home" && !typing) {
      go("first");
    } else if (e.key === "End" && !typing) {
      go("last");
    } else if (e.key === "Enter" && selection.focus) {
      e.preventDefault();
      showDetails();
    } else if (e.key === " " && !typing && selection.focus) {
      e.preventDefault();
      openMany(selection.targets(listed()));
    } else if (e.key === "Backspace" && mod && !e.shiftKey && !e.altKey && (e.target === input || !typing)) {
      e.preventDefault();
      // in the search field it clears the search; elsewhere it deletes the papers selected, if there are any
      const picked = ordered(selection.selected);
      if (e.target !== input && picked.length) askDelete(picked);
      else layout.library.query = "";
    } else if (e.key === "Escape" && typing) {
      e.preventDefault();
      input?.blur();
    } else if (e.key === "Escape" && readRow) {
      e.preventDefault();
      reading = false;
    } else if (e.key === "Escape" && !typing && selection.selected.size) {
      e.preventDefault();
      selection.only(null);
    } else if (e.key === "Escape" && !typing && filterChips.length) {
      // last, the search and the filters: all the papers, the search field left alone
      e.preventDefault();
      layout.library = NO_FILTERS;
    } else if (/^[1-9]$/.test(e.key) && !typing && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      e.preventDefault();
      togglePinned(Number(e.key) - 1);
    } else if (e.key === "s" && !typing && !e.metaKey && !e.ctrlKey && !e.altKey && selection.focus) {
      e.preventDefault();
      star(selection.targets(listed()));
    } else if (matches(e, allShortcut) && !typing) {
      e.preventDefault();
      selection.selected = new Set(listed());
    }
  }

  /** Click on a tag: filter by it too, or not any more; ⌘-click: as an alternative to the last tag filter. */
  function filterByTag(tag: string, alternative: boolean) {
    layout.library.tags = toggleTag(layout.library.tags, tag, alternative);
    showLibrary();
  }

  function clearSearch() {
    layout.library.query = "";
    input?.focus();
  }

  /** The × of a chip. */
  function dropFilter(chip: Chip) {
    layout.library = without(layout.library, chip);
  }

  /** A library added, in the notice: its name and number of papers, or why it cannot be read. */
  const addedText = (l: { bib: string; count: number; error: string | null }) =>
    `${fileName(l.bib)} (${l.error ? `cannot be read: ${l.error}` : `${l.count} ${l.count === 1 ? "paper" : "papers"}`})`;

  /** A .bib of the library that could not be read, found elsewhere (Locate…): in its place in the library. */
  async function locate(bib: string) {
    const to = await choose({ title: `Locate ${fileName(bib)}`, filters: [{ name: "BibTeX", extensions: ["bib"] }] });
    if (typeof to === "string") replaceBib(bib, to);
  }

  /** A .bib of the library put in the place of another, or taken out of the library (none): the settings change,
   *  the library is read again. */
  async function replaceBib(from: string, to: string | null) {
    try {
      await invoke("replace_bib", { from, to });
    } catch (err) {
      say(String(err));
    }
  }

  /** A tab to the front. */
  async function activate(id: string) {
    if (await leave(id)) toFront(id);
  }

  /** ⌃Tab: the next paper open, after the last the library, then the first again; ⌃⇧Tab: the one before. */
  function cycle(step: number) {
    const tabs = [null, ...layout.open];
    const at = tabs.indexOf(front);
    const next = tabs[(at + step + tabs.length) % tabs.length];
    if (next) activate(next);
    else showLibrary();
  }
</script>

{#if missing}
  <PapersMissing version={missing.version} onclose={() => (missing = null)} />
{/if}
{#if adding}
  <Add
    bind:this={sheet}
    bib={addTo(!adding.initial)}
    rows={byId}
    forId={adding.id}
    pdf={adding.pdf}
    choose={adding.choose}
    initial={adding.initial}
    onadd={addPapers}
    onchange={changePaper}
    onshow={showPaper}
    onclose={closeSheet}
  />
{/if}
{#if deleting}
  <DeleteSheet
    papers={deleting.papers}
    note={deleting.note}
    ondelete={doDelete}
    oncancel={() => (deleting = null)}
  />
{/if}
{#if overlay}
  <div class="drop">
    <span>
      {overlay.sheet
        ? "Drop the PDF to use it"
        : overlay.id
          ? `Drop the PDF to add it to ${byId.get(overlay.id)?.key ?? "the paper"}`
          : "Drop the PDF to add a paper"}
    </span>
  </div>
{/if}

<main class:hidden={layout.tab !== "library"}>
  {#if layout.showSidebar}
    <aside class="sidebar" style:width="{layout.sidebar}px">
      <Sidebar
        {libraries}
        bibs={layout.library.bibs}
        {views}
        tags={sidebarTags}
        view={layout.library.view}
        filtered={(tag) => hasTag(layout.library.tags, tag)}
        {pinned}
        open={layout.openTags}
        onlibrary={(bib, toggle) => {
          layout.library.bibs = chooseLibrary(layout.library.bibs, bib, toggle);
          showLibrary();
        }}
        onlocate={locate}
        onremove={(bib) => replaceBib(bib, null)}
        onview={(v) => {
          layout.library.view = v;
          showLibrary();
        }}
        ontag={filterByTag}
        onfold={fold}
        onrename={rename}
        onpin={pin}
        ondownload={(pdf, id) => (adding = { id, pdf, choose: false })}
        onshow={show}
      >
        {#snippet saved()}
          <SavedSearches
            searches={savedSearches.map((s) => ({ name: s.name, count: savedCounts[s.name] ?? 0 }))}
            shown={shownSaved}
            refusal={(name, own) => refusal(savedSearches, name, own)}
            onapply={applySaved}
            onrename={(name, to) => keepSaved(renamed(savedSearches, name, to))}
            onupdate={(name) => keepSaved(changed(savedSearches, name, () => currentSaved(name)))}
            ondelete={(name) => keepSaved(removed(savedSearches, name))}
          />
        {/snippet}
      </Sidebar>
    </aside>
    <Splitter bind:width={layout.sidebar} side="left" min={160} max={420} />
  {/if}
  <div class="right">
    <header>
      {@render tabs()}
        <div class="search">
          <input
            bind:this={input}
            bind:value={layout.library.query}
            type="search"
            placeholder="Search: words, author:, year:2010-2015, tag:, has:pdf, -exclude"
            spellcheck="false"
            autocomplete="off"
          />
          {#if layout.library.query}
            <button class="clear" title="Clear the search ({label({ key: 'Backspace', mod: true })})" aria-label="Clear the search" onclick={clearSearch}>×</button>
          {/if}
        </div>
        <SaveSearch
          saved={shownSaved}
          suggestion={tabFilters(layout.library) || "All papers"}
          refusal={(name) => refusal(savedSearches, name)}
          onsave={(name) => keepSaved(savedAdded(savedSearches, currentSaved(name)))}
        />
        <span class="count">{notice ?? summary}</span>
      <span class="spacer"></span>
      <button class="tool" title="Add a paper ({label(commands.add)}), or drop a PDF on the window"
        onclick={() => (adding = { id: null, pdf: null, choose: false })}>Add…</button
      >
      {#if beside}
        <button
          class="tool"
          class:on={layout.showDetails}
          title="The details of the paper beside the list ({label(commands.details)})"
          onclick={() => (layout.showDetails = !layout.showDetails)}>Side view</button
        >
      {/if}
    </header>
    <div class="content">
      <section class="library" {...{ [DROP_NEW]: "" }}>
          <div class="chips">
            {#each filterChips as chip, i (chip.kind + chip.text)}
              {#if i}<span class="sep" aria-hidden="true">›</span>{/if}
              <span class="chip {chip.kind}">
                <span class="text" title={chip.text}>{chip.text}</span>
                <button aria-label="Remove the filter {chip.text}" onclick={() => dropFilter(chip)}>×</button>
              </span>
            {/each}
            <span class="spacer"></span>
            <button class="sort" title="The order of the papers: the library's (the newest first), or by a column" onclick={sortMenu}>
              {sortText(layout.sort)} ▾
            </button>
            <LookSwitch bind:look={layout.look} />
            {#if selection.selected.size > 1}
              {@const ids = ordered(selection.selected)}
              <div class="selbar">
                <span>{ids.length} selected</span>
                <button onclick={() => openMany(ids)}>Open</button>
                <button onclick={() => star(ids)}>☆ Star</button>
                <button onclick={() => editTags(ids)}>Tags…</button>
                <button onclick={() => copyMany(ids, "pandoc")}>Copy [@keys]</button>
                <button onclick={() => exportBib(ids)}>Export…</button>
                <button onclick={() => askDelete(ids)}>Delete…</button>
                <span class="spacer"></span>
                <button class="plain" onclick={() => selection.only(null)}>Clear selection</button>
              </div>
            {/if}
          </div>
        {#if status.state === "loading" && !rows.length}
          <p class="empty">Loading the library…</p>
        {:else if status.state === "failed"}
          <p class="empty error">{status.error}</p>
        {:else if status.state === "no-library"}
          <p class="empty">
            No library yet. <button class="link" onclick={() => invoke("open_welcome")}>Set up a library</button>
          </p>
        {:else if unreadShown.length && !shown.length}
          <!-- a library chosen that could not be read: why, and what to do -->
          {#each unreadShown as library (library.bib)}
            <p class="empty error" title={library.bib}>
              {fileName(library.bib)} cannot be read: {library.error}.
              <button class="link" onclick={() => locate(library.bib)}>Locate…</button>
              <button class="link" onclick={() => replaceBib(library.bib, null)}>Remove from the library</button>
            </p>
          {/each}
        {:else if !rows.length}
          <p class="empty">No paper yet.</p>
        {:else if emptyChosen.length && !shown.length}
          <p class="empty">No paper in {emptyChosen.map((l) => fileName(l.bib)).join(", ")} yet.</p>
        {:else if matched && !shown.length}
          <p class="empty">No paper matches.</p>
        {:else}
          <div class="rows">
            <Table
              rows={shown}
              {columns}
              selected={selection.selected}
              focus={selection.focus}
              sort={layout.sort}
              look={layout.look}
              scroll={table.scroll}
              onscrolled={(top) => (table.scroll = top)}
              oncolumns={setColumns}
              onsort={(sort) => (layout.sort = sort)}
              onselect={select}
              onclickrow={(id) => selection.release(id)}
              onopen={showDetails}
              onmenu={rowMenu}
              ondrop={openMany}
              onstar={(id) => star([id])}
            />
            {#if readRow}
              {@const row = readRow}
              <Reader source={row.container ?? ""} tint="var(--accent)" onback={() => (reading = false)}>
                {#snippet title()}{row.title}{/snippet}
                {#if item}{@render paperDetails(item)}{/if}
              </Reader>
            {/if}
          </div>
        {/if}
      </section>
      {#if beside && layout.showDetails}
        <Splitter bind:width={layout.details} side="right" min={260} max={600} />
        <aside class="details" style:width="{layout.details}px">
          {#if item}
            {@render paperDetails(item)}
          {:else}
            <p class="empty">No paper selected</p>
          {/if}
        </aside>
      {/if}
    </div>
  </div>
</main>

<!-- the Papers tab: the papers open in its sidebar, the PDF of the one in front, its details beside it on demand -->
<main class:hidden={layout.tab !== "papers"}>
  {#if layout.showSidebar}
    <aside class="sidebar" style:width="{layout.sidebar}px">
      <OpenPapers {papers} active={layout.active} dirty={editor.changed ? editor.id : null} onpaper={activate} onclose={closePaper} />
    </aside>
    <Splitter bind:width={layout.sidebar} side="left" min={160} max={420} />
  {/if}
  <div class="right">
    <header class="reading">
      {@render tabs()}
      {#if reader}
        <ReaderBar {reader} onclose={closeActive} />
      {/if}
      <span class="spacer"></span>
      {#if front}
        {@const id = front}
        <!-- what was just done, floating over the bar left of its buttons: nothing moves (under the bar, the PDF view
             of macOS would hide it) -->
        <div class="actions">
          {#if notice}{#key notice}<span class="pill" role="status">{notice}</span>{/key}{/if}
          <button
            class="tool icon"
            class:on={layout.paperDetails}
            title="Details: those of the paper beside its PDF ({label(commands.details)})"
            aria-label="Details"
            onclick={() => (layout.paperDetails = !layout.paperDetails)}
          >
            <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"
              ><rect x="1.7" y="2.7" width="12.6" height="10.6" rx="1.6" fill="none" stroke="currentColor" stroke-width="1.3" /><path
                d="M9.8 2.7v10.6"
                fill="none"
                stroke="currentColor"
                stroke-width="1.3"
              /></svg
            >
          </button>
          <button class="tool in-library" title="Show in Library: the paper selected there" aria-label="Show in Library" onclick={() => show(id, false)}
            ><span class="wide">In Library</span><svg class="narrow" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"
              ><path d="M2 3.5h7M2 8h7M2 12.5h7M11.5 5.5 14 8l-2.5 2.5M14 8H9.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg
            ></button
          >
          <span class="split">
            <button class="tool cite" title="Copy the citation, in the style of the settings" onclick={() => citeCopy(() => copyCited([id]))}
              >{citeCopied ? "✓" : "Cite"}</button
            ><button class="tool" title="Copy the key, [@key], \cite{'{'}key{'}'}, the BibTeX or the DOI link" aria-label="Other ways to copy" onclick={() => citeMenu(id)}>▾</button>
          </span>
        </div>
      {/if}
    </header>
    <div class="content">
      <section class="pdf">
        {#if reader}
          {#key reader}<ReaderView {reader} />{/key}
        {:else}
          <p class="empty">No paper open. Space or Enter in the Library opens one.</p>
        {/if}
      </section>
      {#if front && layout.paperDetails}
        <Splitter bind:width={layout.details} side="right" min={260} max={600} />
        <aside class="details" style:width="{layout.details}px">
          {#if item}{@render paperDetails(item)}{/if}
        </aside>
      {/if}
    </div>
  </div>
</main>

{#snippet paperDetails(item: Item)}
  <Details
    {item}
    rows={targets}
    {tags}
    filtered={(tag) => hasTag(layout.library.tags, tag)}
    ontag={filterByTag}
    onset={(add, remove) => write(() => setTags(targets.map((r) => r.id), add, remove))}
    onopen={() => open(item.id)}
    {editor}
    onedit={() => edit(item.id)}
    onaddpdf={() => addPdf(item.id)}
    onfiles={(files, del) => write(() => setFiles(item.id, files, del))}
    onattach={(files, replace) => write(() => attachFiles(item.id, files, replace))}
    onsave={saveEdit}
    oncancel={() => leave(null)}
  />
{/snippet}

<style>
  main {
    display: flex;
    height: 100vh;
  }
  /* another tab in front: the library keeps its state (the selection, the scroll, the edit) */
  main.hidden {
    display: none;
  }

  .sidebar {
    flex: none;
    overflow-y: auto;
    background: var(--sidebar);
    border-right: 1px solid var(--line);
  }

  .right {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .content {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .library,
  .pdf {
    flex: 1;
    min-width: 320px;
    display: flex;
    flex-direction: column;
  }

  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 46px;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
  }
  /* the Papers tab's: the PDF's controls and its buttons, closer, so they fit beside the sidebar */
  header.reading {
    gap: 7px;
    container-type: inline-size;
  }
  /* In Library: its words, or in a narrow bar its mark */
  .tool.in-library .narrow {
    display: none;
  }
  @container (max-width: 1080px) {
    .tool.in-library {
      padding: 4px 7px;
    }
    .tool.in-library .wide {
      display: none;
    }
    .tool.in-library .narrow {
      display: block;
    }
  }
  /* the search keeps its width: what is next to it stays in place */
  .search {
    position: relative;
    flex: 0 1 50%;
    min-width: 160px;
    max-width: 560px;
    display: flex;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 28px;
    padding: 0 24px 0 10px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: transparent;
    color: var(--fg);
    font: inherit;
    outline: none;
  }
  input:focus {
    border-color: var(--accent);
  }
  /* the × is the field's own, same on every platform */
  input::-webkit-search-cancel-button {
    display: none;
  }
  .clear {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 20px;
    height: 20px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: none;
    color: var(--muted);
    font-size: 15px;
    line-height: 20px;
  }
  .clear:hover {
    background: var(--line);
    color: var(--fg);
  }
  /* above the table: the filters on (library › view › tags › search), the order, the look */
  .chips {
    position: relative;
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
    font-size: 12px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    max-width: 260px;
    padding: 1px 2px 1px 8px;
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--fg);
  }
  .chip .text {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .chip button {
    flex: none;
    width: 16px;
    height: 16px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: none;
    color: var(--muted);
    font-size: 13px;
    line-height: 16px;
  }
  .chip button:hover {
    background: var(--line);
    color: var(--fg);
  }
  .sort {
    padding: 0;
    border: none;
    background: none;
    color: var(--muted);
    font: inherit;
  }
  .sort:hover {
    color: var(--fg);
  }
  /* room for "99999 papers · 999 selected": the export stays in place */
  /* its room kept (what follows stays in place as it changes), unless the bar is too narrow: then it gives it */
  .count {
    flex: 0 1 23ch;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* a PDF is over the window: the frame says where it would go */
  .drop {
    position: fixed;
    inset: 6px;
    z-index: 10;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    box-sizing: border-box;
    padding-bottom: 18px;
    border: 2px dashed var(--accent);
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 8%, transparent);
    pointer-events: none;
  }
  .drop span {
    padding: 4px 12px;
    border-radius: 6px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 12px;
  }
  /* two or more papers selected: what acts on them all, over the chips (nothing below moves) */
  .selbar {
    position: absolute;
    inset: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 12px;
    background: color-mix(in srgb, var(--accent) 8%, var(--bg));
    color: var(--fg);
  }
  .selbar button {
    padding: 2px 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
    color: var(--fg);
    font: inherit;
  }
  .selbar button.plain {
    border: none;
    background: none;
    color: var(--muted);
  }
  .spacer {
    flex: 1;
  }
  .tool {
    flex: none;
    white-space: nowrap;
    padding: 3px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: none;
    color: var(--fg);
    font: inherit;
    font-size: 12px;
  }
  .tool.on {
    background: var(--line);
  }
  /* the buttons of the Papers tab, on one line; what was just done floats left of them */
  .actions {
    position: relative;
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .actions .tool {
    white-space: nowrap;
  }
  .actions .tool.icon {
    padding: 4px 7px;
  }
  .actions .tool.icon svg {
    display: block;
  }
  .pill {
    position: absolute;
    right: calc(100% + 10px);
    top: 50%;
    transform: translateY(-50%);
    max-width: 360px;
    overflow: hidden;
    padding: 3px 10px;
    border-radius: 11px;
    background: var(--fg);
    color: var(--bg);
    font-size: 12px;
    white-space: nowrap;
    text-overflow: ellipsis;
    pointer-events: none;
    animation: pill 4s ease forwards;
  }
  @keyframes pill {
    0% {
      opacity: 0;
    }
    5%,
    85% {
      opacity: 1;
    }
    100% {
      opacity: 0;
    }
  }
  /* Cite and its ▾, one button; Cite as wide as its ✓ after a copy */
  .split .cite {
    min-width: 44px;
  }
  .split {
    display: flex;
  }
  .split .tool:first-child {
    border-radius: 6px 0 0 6px;
  }
  .split .tool + .tool {
    padding: 3px 6px;
    border-left: none;
    border-radius: 0 6px 6px 0;
  }

  .details {
    flex: none;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--line);
  }
  /* the table, and the paper read over it: the table stays as it was, scrolled where it was */
  .rows {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .empty {
    margin: auto;
    padding: 24px;
    color: var(--muted);
    text-align: center;
  }
  .empty.error {
    color: var(--error);
  }
  button.link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }
</style>
