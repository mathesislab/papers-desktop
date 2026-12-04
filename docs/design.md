# Design and plans

## Principles

- The library is one or more `.bib` files, read as they are (with the
  `biblatex` crate), and the files their entries link to. The app works out
  of the box, with no other tool: papers, JabRef or any editor keeps the
  `.bib` files. It writes a papers library through papers, any other `.bib`
  with its own writer (see *Writing*).
- Everything is in the `.bib` and the PDFs: no account, no database of the
  app as the truth, no settings of the app written in the `.bib`. Tags are
  the `keywords` field, the one grouping there is.
- The PDFs stay plain files in the files directory: any viewer opens them.
- `crates/core` (Rust, no user interface) loads, searches and watches the
  library, and works on any platform: other front ends (a Spotlight add-on,
  a command line) can use it. `src-tauri` is the desktop shell, `src` the
  interface (SvelteKit).

## v0.1.0: the quick panel

A menu-bar app with a global hotkey (`⌥Space`) and a floating panel: search
(words from their start, field filters, phrases, `-` to exclude), results
newest first with the matched words in bold, a year column and a strip of
the matches per year, a preview (first page, citation in a CSL style,
BibTeX), and actions (open, reveal, DOI page, copy key, `[@key]`,
`\cite{key}`, BibTeX). The library reloads when the bibtex file changes.

The panel searches the library alone, at once. Under its list, *Search
OpenAlex for …* (`⌘⇧Enter`) opens the main window's Search tab (shown if
hidden) with the query, less what OpenAlex has not (`tag:`, `key:`, `has:`;
`first:` as `a:`; `onlineOf`), and runs it there.

## The main window (P0, read-only; 0.5)

Two windows with different jobs:

- **Quick panel**, as now: a transient launcher. It floats and hides when
  it loses the focus, which suits a lookup but not a paper kept open while
  writing.
- **Main window** (mockup: `docs/mockups/main-window.html`): a normal
  window, in the Dock and `⌘Tab` while it is open. It opens from the
  menu-bar icon (Open Library), with `⌘O` in the panel, and with the
  library hotkey from any app (`library_hotkey`, `⌃⌥Space` on macOS,
  `Ctrl+Alt+Shift+L` elsewhere; Settings → Search), which shows the Library
  tab, the list in front, its search field ready; `⌘I` in the
  panel opens the selected paper in it. Enter in the panel opens the PDF
  there too, in a tab (`open_pdf` "app", the default), else in the default
  app of the system ("system") or Preview ("preview", macOS); ⌥Enter opens
  it the other way (Settings → Search, *Open PDF in*). The `papers` command
  line keeps the default app.

Three panes, each resized by dragging, the right one hidden on demand:

- **Sidebar**: *Libraries* (with several .bib files: *All libraries*, then one
  row per .bib of the settings, in their order, one with no paper too, as
  the accounts of Mail; a click shows one, `⌘`-click, Ctrl-click
  elsewhere, adds one or takes it out; a right-click: *Remove from the
  Library*, the .bib staying where it is). A .bib that cannot be read (gone,
  a folder, a syntax error) does not take the others with it
  (`Library::load_readable`): its row is red with a ⚠ for a count, why on
  hover, and *Locate…* in its menu, which puts the .bib chosen in its place
  (`replace_bib`); chosen, the list says why, with *Locate…* and *Remove from
  the library*, and Settings → Library says it under its path. It comes in
  once it can be read: its folder is watched, or, while the folder is not
  there (a drive not mounted yet), the file is looked at every 5 s
  (`BibWatch`). A .bib added (Settings → Library, the welcome window,
  *Locate…*) is chosen, among several, and said: *Added refs.bib (0
  papers)*; one with no paper says so in place of the list (*No paper in
  refs.bib yet.*); *Views* (all papers,
  recently opened, recently added, no PDF, broken file links, possible
  duplicates: the same DOI, or the same title and year); the tags with their
  counts (a click filters by the tag, a second click takes the filter off;
  `⌘`-click: below), *★ Starred* first (the tag `starred`, out of the tree).
  The counts of the views and the tags are those within the libraries
  chosen. The papers open are the Papers tab's (below).
- **Library**: a table of the papers of the current set (below): sortable
  columns (authors, year, title, journal, tags, a file marker that tells a
  missing file, a ☆ that stars the paper or unstars it: the tag `starred`,
  `tags.ts` `STARRED`; its header a ★, the starred first), multi-select. `s`
  stars the selection, or unstars it when all are starred. Only the rows on
  screen are drawn (`list/virtual.svelte.ts`); the table scrolls as one, down
  and across, its headers staying at its top. The headers are the three
  tables' (`TableHead`, `list/columns.ts`, the library's, the Feeds and the
  Search tab's): a click sorts, a header dragged moves its column, a
  right-click shows or hides columns. An edge dragged resizes the column to
  its left, following the pointer: the columns before it do not move, those
  after it follow, and the last column gives the room or takes it; at its
  least width, the table grows wider than the window and scrolls across. The
  last column's own edge resizes it, the table no narrower than the window.
  The title (else the last column) takes the room the window gives or takes,
  down to the width kept for it, its least, which a drag leaves as it was
  unless the table grows wider than the window; it changes width in a drag
  only by its own edge. Each column has a least width; their names and widths
  at first are in `library/columns.ts` and `feeds/columns.ts`. The layout
  keeps each table's columns as a list of `{key, width}`; that of an older
  version is read (the library's `{column, width}`, the Feeds and Search tabs'
  widths by column, in their first order; one before `version` 2 shows the
  star column once, where the first order has it). A line above it shows the
  filters that are on as chips, each with an ×: `papers.bib › No PDF › amoc ›
  "ice"`; with no filter, there is no line.
- **Details** of the selected paper: title, authors, tags, file (open,
  reveal), fields, citation, BibTeX (folded).

**Tabs.** A switch at the start of the toolbar, *▢ | Library | Feeds |
Search* (`⌘1` to `⌘4`, in the Window menu: *Open Papers*, *Library*,
*Feeds*, *Search*), shows one of the tabs of the window, each in its colour
(the papers orange, *Library* blue, *Feeds* green, *Search* violet): a light
tint behind, full in front, so that each is told apart at a glance. The
first, the **Papers** tab, is a PDF and the number of papers open, dimmed
with none (and then off, but as a place to drop rows on: below).

- **Papers** (`OpenPapers.svelte`, in `LibraryView.svelte`): its sidebar
  lists the papers open (author, year and title in full, as a tab bar
  cannot; a × closes one, a dot says its BibTeX is being edited), its main
  pane shows the PDF of the one in front (`layout.active`), and its toolbar
  the PDF's controls (outline, find, page, zoom, ↗ the default app, ✕), then
  *Details* (an icon; `⌘⌥I` here: the details of the paper beside its PDF,
  `layout.paperDetails`), *In Library* (Show in Library: the paper selected
  in the Library tab, the filters taken off if they hide it) and *Cite ▾*
  (Cite copies the citation in the style of the settings; ▾ the key,
  `[@key]`, `\cite{key}`, the BibTeX, the DOI link), on one line. The find
  field gives the room; a bar narrower than 1080 px (the window, the sidebar)
  drops the page count and shows In Library as its mark (a container query
  on the bar). A copy
  made, Cite says ✓ for 1.5 s; anything else to say (a failure) floats in
  the bar left of them, as a pill that fades: nothing moves, and under the
  bar the PDF view of macOS would hide it. Space (or *Open*) in the library
  opens a paper there, as do a paper opened from the panel and from the
  Feeds and Search tabs.
- `⌘W` (and Esc out of a field) closes the paper in front, which shows the
  paper above it in the sidebar of the Papers tab, else the one below. The
  last paper closed, the window shows the place last shown in its history
  that is no paper (the Library, Feeds or Search tab; not kept across
  launches), else the Library tab (`afterClose` in `navigation.ts`). A
  setting shows the library at once instead (`after_close`, "next" by
  default, so a settings file that does not have it gets that).
  With no paper in front, `⌘W` closes the window.
- `⌘⇧]` and `⌘⇧[` (Ctrl+Shift elsewhere; *Show Next Tab* and *Show Previous
  Tab* of the Window menu) and `⌃Tab` go through the papers and the library:
  Library → paper 1 → … → Library. `⌘1` shows the paper last in front.
- `⌘§` and `⌘±` (`⌘⇧§`, the key left of 1; *Show Next View* and *Show
  Previous View* of the Window menu) go through the tabs shown, in their
  order, as ``⌘` `` goes through the windows of an app: Papers (with papers
  open, the one last in front) → Library → Feeds → Search → Papers. The key
  is no accelerator of a menu item: `set_keys` in `menu.rs` sets it.

`LibraryView.svelte` draws both the Library and the Papers tab (the library's
rows and the editor are theirs; the window's history, which closing the
last paper follows, is the page's); `FeedsView.svelte` and
`SearchView.svelte` the others. The page, `src/routes/main/+page.svelte`,
keeps the layout, the tabs in one table (`TABS`) shown as their switches
say, and passes the commands on. The library stays behind the other tabs,
hidden, with its selection, scroll and edit; the PDF of the Papers tab is
made again when the tab comes back, at the page it was left at
(`layout.pages`), and steps aside for a sheet (`Reader.cover`). In Feeds and
Search `⌘W` closes the window, `⌘N` opens the Add sheet, `⌘F` goes to the
tab's search. The page passes the keys to the tab in front only
(`LibraryView.key`, `FeedsView.key`, `SearchView.key`): no tab's keys leak
into another. The layout (`src/lib/layout.ts`, pure and tested by
`scripts/layout.test.ts`) keeps the tab in front (`tab`), the papers open
and the one in front of the Papers tab (`open`, `active`; a layout of before
with a PDF in front of the library shows it in the Papers tab), the Feeds
tab's own (`feeds: {filters, columns, shown}`, below) and the Search tab's
(`search`: its state and columns); a layout of before (`view`,
`feedColumns`, `feedsShown`, `searchColumns` beside the rest) is read into
them.

**The library tab is the current set**, and keeps it while papers are opened
and closed: going back shows the same list, the selection and where it was
scrolled to. Another search or filter shows the list (a paper read in place
of it let go). The set is the
product of four filters (`src/lib/library/filters.ts`, a pure function of the
rows, tested by `scripts/filters.test.ts`, `npm test`):

- **Library**: all libraries, or some .bib files (a click on a row chooses
  it alone, `⌘`-click adds it or takes it out); one chip, `Library: a.bib,
  b.bib` with several.
- **View**: all papers, recently opened, recently added, no PDF, broken file
  links, possible duplicates. *All papers* takes the view filter off, and only
  that.
- **Tags**: any number, clicked in the sidebar (or in the details), in
  groups of alternatives: a click adds a tag as a group of its own, which a
  paper must have too; `⌘`-click adds it to the last group (a paper may have
  it instead: `Tag: amoc, ice`), a group of its own when there is none, or
  takes it out. A paper must have a tag of every group (a tag counts the tags
  under it: `climate` finds `climate/amoc`). They are filters of their own, a
  chip per group, highlighted in the sidebar, not text of the search field: the field keeps
  what was typed, and a click on a tag does not change it. A `tag:` typed in
  the field works as before, as part of the search (`tag:`, `-tag:` and the
  rest of the syntax); the core is asked for the search text followed by a
  `tag:` term per group (`tag:amoc,ice`). The filters of a layout from before
  the groups (`bib`, `tags` of strings) are read as one library and a group
  per tag.
- **Search**: the text of the field. It stays when the view, library or tags
  change and when papers are opened, until it is cleared: the × in the field,
  or `⌘⌫` (Ctrl+Backspace elsewhere) in the field, where it clears it;
  elsewhere in the library `⌘⌫` deletes the selection (*Delete*, below), or
  clears the search when nothing is selected. `Esc` leaves the field; `/` and
  `⌘F` go to it.

Library, view, tags and search are kept in the layout (`window.json`, `library`)
and come back at the next start; a .bib file no longer in the library is
dropped.

**Saved searches** (`SaveSearch.svelte`, `SavedSearches.svelte`, `saved.ts`,
shared with the Feeds tab, whose saved views they are): the + next to the
search field (*Save this search…*) saves the filters shown and the sort of the
table under a name, typed in a field that opens under it (the filters in a few
words offered; a blank name or one taken, in any case, refused); a ✓ when a
saved search is what the tab shows, its name on hover.
A *Saved* section at the top of the sidebar lists them, each with the
number of papers it shows (each set made as the library tab makes it: the
core's `matching` for its search, then `currentSet` with the lists of the
views); a click shows one in place of the filters and sort (a .bib no longer
there dropped), the one shown selected (`sameFilters`: the same libraries,
view, groups of tags in any order, search; and the same sort).
Right-click: *Rename…* (in its row), *Update to the Filters Shown*,
*Delete*. Kept in `settings.json`, `saved_searches: [{name, filters,
sort}]` (the page's shapes, checked by `restored` when read;
`set_saved_searches`, as the pinned tags: not in the settings window, which
keeps them when it saves, `Elsewhere`). A paper shown after it was added or merged takes the filters off if
they would hide it.

**Several papers at once** (`LibraryView.svelte`, `Table.svelte`, `rowmenu.ts`,
`selection.ts`, pure and tested by `scripts/selection.test.ts`; the selection
itself is `list/selection.svelte.ts`, the three tabs', on `list/order.ts`:
⇧ ranges, the keys' steps, and after a delete, a move or a removal the row
after the last one gone):

- *Open*: Space, or *Open* in the context menu, opens every paper selected as
  a tab (`openPapers`, the first in front); Enter or a double-click shows the
  details (a click on one of several selected keeps them selected until the
  button is released, as in Finder, so that they can be dragged). Above 5 papers it asks first (*Open 12 papers?*). A paper
  without a file opens its web page in the browser, as before.
- *Drag* rows (the selection if the row is in it, else the row) onto the
  PDF of the tab switch: they open in the Papers tab. The drag is made of
  pointer events (`drag.svelte.ts`: the page's own drag and drop is the
  window's drop of PDFs); a label follows the pointer, the switch's PDF shows
  a frame and *Drop to open*, and fills when the pointer is over it; `Esc`
  cancels.
- *Open in Preview* (macOS; *Open in default app* elsewhere): the PDFs of the
  selection outside the app (`open_pdfs`, the opener plugin: Preview on macOS,
  the system's default app elsewhere). A paper without a PDF is skipped, and
  the notice says how many (*Opened 3 PDFs, 2 papers without a PDF skipped*).
- *The context menu of a row* (right-click; on the selection if the row is in
  it, else on that row, which becomes the selection): *Open*, *Open in
  Preview*, *Reveal in Finder*, *Open DOI page*; *Copy [@key]* (`[@a; @b]` for
  several), *Copy BibTeX* (one after the other), *Copy citation* (the style of
  the settings, one per line), *Edit BibTeX* (one paper: the editor of the
  details); *Star* / *Unstar* (as the Feeds tab says it); *Tags ▸* (the tags
  pinned to the keys, then the most used, each a check that puts it on the
  papers or takes it off; *Edit tags…* opens the field of the details); *Add
  PDF…* (one paper without a file); *Copy to ▸* and *Move to ▸* (the other
  .bib files, when there are several); *Export selection…*; *Delete…*. What
  does not apply is disabled (no PDF, no DOI).
- *Delete…* (the menu, `⌘⌫` on the selection): *Delete 3 papers?* with a block
  per paper (scrolls): its key, its citation in the style of the settings (as
  the preview shows it), and each file it links on a line of its own with a
  checkbox (off; *(no PDF)* when it has none), and a line on where the ticked
  files go. The button says *Delete 3 papers, 2 files*. Only the ticked files
  are deleted. Then the next row is selected.

**Downloads panel** (`Downloads.svelte`, `downloads.rs`, `downloads.ts` with
`scripts/downloads.test.ts`): at the bottom of the sidebar, over the list when
it scrolls, a panel headed *Quick folder view: Downloads* (the folder's name)
for the PDFs that have not been added yet. It is not part of the library, and
looks it: a slightly different background and a dashed top edge. In the header
a button (a folder with an arrow going out) opens the folder in Finder (the
file manager elsewhere), and a menu
(the … button, or a right-click on the panel) has *Choose Folder…*, *Show in
Finder* and *Hide*.

- *The list*: the PDFs of the folder (`.pdf` in any case; not those of the
  folders in it, nor hidden files), newest first by the later of the file's
  modification and creation time, each with its name, size and date (the time
  today, else the day). A long list scrolls within the panel, which takes at
  most a quarter of the window's height. A `notify` watcher on the folder
  (`DirWatch`, events on PDFs only, debounced by half a second, as a download
  is written in pieces and renamed) tells the page (`downloads` event), so
  files appear and go by themselves.
- *Drag* a PDF onto the library table: the Add sheet with that PDF, as for a PDF
  dropped on the window; onto the empty *No PDF* preview of a paper: the sheet
  to add it to that paper. A double-click opens the sheet with the PDF as a new
  paper. The drag is made of pointer events (`pdfDrag` in `drag.svelte.ts`), as
  the drag of rows is, not the page's drag and drop, which the window's drop of
  PDFs shares the page with; a label follows the pointer, the target shows the
  same frame as a PDF dropped from outside, `Esc` cancels.
- *In the library already* (muted, with a check): a file that a paper links (the
  same path) or that has the same contents as a file of the library (compared
  among files of the same size, so that few are read). So a PDF added with *Copy*
  or *Leave in place* is marked, and is not mistaken for a new one. Which paper
  and which file is told (`Match` of `downloads.rs`: the paper's id and key, its
  file relative to the folder of its .bib, or the full path elsewhere, and
  whether it matched by contents only; a paper once): in the tooltip,
  *in the library: KEY — files/x.pdf* (*same contents as* for a match by
  contents), a line per paper; and the right-click menu of the PDF has *Show KEY
  in the library* (one item each, when several papers have it), which selects
  the paper in the library tab with its details.
- *Moved into the library* (`Listed` of `downloads.rs`, in memory until the app
  quits): a PDF that leaves the folder for the library stays listed in its
  place, lighter, with *In library: KEY* (the same menu to show the paper; no
  drag, no double-click: it is no longer there). It is the file a paper links
  now, moved: the same device, inode and size (a rename keeps them; a move to
  another disk, a copy then a delete, is not seen), looked for for a minute
  while the library is read again; a PDF deleted is not in the library, and
  goes. Taken back (undo), it is in the folder again.
- *Settings*: *Downloads panel* (shown by default, also for a `settings.json` from
  before it) and *Downloads folder* (`downloads_panel`, `downloads_folder`:
  `~/Downloads` by default, *Choose…* with the folder dialog). *Hide* in the
  panel's menu and *Choose Folder…* set the same settings (`set_downloads_panel`,
  `set_downloads_folder`), and the settings window follows.
- *Privacy*: only the file names, sizes, dates and inodes of that one folder are
  read (and the contents of a PDF of it with the size of a file of the library, to
  compare them); nothing is sent anywhere. Tests (`downloads.rs`) use temporary
  folders, never the real one.

A paper tab shows its PDF in the app, with the details beside it: on macOS
in a native view of PDFKit, as Preview shows it (smooth scrolling and zoom;
later, annotations written in the PDF), placed over the reader area of the
page (tauri-plugin-pdfkit, github.com/mathesislab/tauri-plugin-pdfkit: its
`open` takes the PDF's path, `pdf_path` of the app; the page in view comes as
`pdfkit:page`; zoomed as the text of the windows, `text_size::factor`); elsewhere with pdf.js (to tune when Linux comes: its drawing on the
GPU, fewer redraws). Find, zoom and the outline (a strip at the left of the
PDF) drive either. A native view lies above all of the web view, the modals of
the page (the Add sheet, the delete question, the papers-missing notice) included:
each holds `holdModal` (`modal.svelte.ts`) while it is open, and the page has
the reader step aside (`Reader.cover`: PDFKit's view is hidden, the plugin's `cover`,
and the keys go to the page; shown again, with the keys, when the last modal
has closed). A pdf.js PDF is in the page, under the modals by their z-index. The tab in front (Library or Feeds), the library tab, the open papers, their pages, the pane widths and the
details shown or not are kept in the data folder of the app (`window.json`), as
the recent papers are (`recent.json`) and the dates added (`added.json`); the window opens again at start if it was open at the end.

A gear button at the bottom of the sidebar opens the settings window, as the
app menu's Settings… does. Its tabs, Library, Feeds, Score, Search, General and Advanced
(`⌘1`…`⌘6`), are the sections `open_settings` names; `updates` is the Updates of
General, looked for at once. The tab shown stays while the window is open; Library at first.

**Text size** (setting, five levels: Smallest 0.9, Smaller 1.0, Default 1.1,
Larger 1.25, Largest 1.4; Smaller is the size before the setting): the zoom of
the web views of all windows (`text_size.rs`, `Webview::set_zoom`, as a
browser's), so everything scales; one level for the windows, kept in
`settings.json` and applied at once. The panel and the settings window, of a
fixed size, grow with it (within the screen). `⌘+` `⌘-` `⌘0` (Ctrl elsewhere)
step through the levels and reset to Default, in every window; in the main
window, with a PDF in front they are the zoom of the PDF (and `⌘0` its fit to
the width) instead. The native PDF view is placed in points, so its frame is
the page's multiplied by the zoom. The View menu (macOS) shows *Zoom In* as
`⌘+`, as Safari does: a menu accelerator of muda is a key, `=`, which would
show `⌘=`, so `menu.rs` sets the key equivalent of the item to `+` once the
menu is made; AppKit does not match `⌘=` to it, so the page takes that key
(`zoomStep`; with the native PDF view in focus `⌘=` does nothing). Elsewhere
there is no menu: the page takes `+` and `=` alike.

A tag or the selection exports to a `.bib` file, e.g. a manuscript's
`references.bib` (for texmark).

**Recently added** (#1; `added.rs`, the view in `filters.ts`): the last 100
papers added to the library chosen, newest first, before the tags and the
search narrow them, with an *Added* column (the date as the Downloads panel
writes it; shown in that view, its width kept while the window is open, and in
the column menu of any view). Nothing in a `.bib` tells when an entry came, so
the app keeps it: `added.json` in its data folder, for each .bib (by its real
path) each key with the time it was first seen (`added`, Unix seconds, or
`null`) and what tells the paper apart (`doi`, `title`: the identity of
`papers_core::Identity`, by which duplicates are found). Not portable: another
computer starts again. Each time the library is read, a thread of its own (the
library shows at once; the page is told, `added`) compares its keys with the
file:

- a key not there yet takes the time papers' history gives it
  (`History::entry_times` of papers-rs: the oldest state on the line of the
  head whose bibtex has the key; exact for anything written through papers or
  papers-rs, the app included). The keys of the oldest state are not dated by it:
  they were there before the history began (the library before its first
  recorded command). The history is read once per .bib, each piece of text once
  (the states share them): about 0.2 s for a library of 4000 entries and 1000
  steps;
- else, the first time a .bib is seen, the modification time of its PDF, or no
  date at all (an older paper, not in the view);
- else, later, the time it is seen (a plain .bib, an editor);
- a key that comes when another goes, the same paper (the same DOI, or the same
  title and year), takes the date of that one: a key renamed (`papers edit
  --key`, `check --auto-key`) keeps it. A key gone is dropped; a .bib no longer
  in the library is kept as it was, in case it comes back.

## Writing (P1)

- **A papers library** (a `.papers/config.json` next to its `.bib`, naming
  it) is written by papers, so that a change from the app or from a
  terminal has the same format, naming and history. A setting says what
  writes it (*Writes papers libraries*): **papers-rs, built in (the
  default)**: the commands run in the process (`papers_rs::command` and
  `history`), no subprocess, no Python; or **a papers command** (3.0.0b4 or
  later, with `edit --from` and `--porcelain`): any command line of the
  papers standard (papers-cli, the `papers-rs` program, another): the
  `papers` setting, else the one the login shell finds, run with the PATH of
  the login shell (its git) and `--porcelain`, whose output tells the keys
  added and the papers already in the library. They are interchangeable: the
  same files, the same history store and lock, so a step of one is undone by
  the other. In `writer.rs` each is an implementation of `PapersWriter`
  (`writer/builtin.rs`, `writer/command.rs`); the commands of the app group
  the changes by library and hand them to it. Built in, a library with a pool
  is written as the others: the entries it adds go to the pool, and those it
  changes too with `auto-push`, as papers does (a conflict with the pool is
  left to `papers sync`); with a command not found, a papers library is
  read-only, and a dialog tells how to install it, with copyable commands
  (from git, `papers-cli @ git+https://github.com/perrette/papers@v3`,
  until a release has 3.0.0b4).
- **An email** (setting, empty by default, never filled in by the app: not
  the system's, not git's): used only when set. The DOI fetch gives it in
  its User-Agent, `Papers Desktop/<version> (mailto:<email>)`, as Crossref
  and doi.org recommend; OpenAlex takes it as `mailto` (`OpenAlex`): the
  lookup of a free PDF in the sheet that adds a paper (below) sends it. Empty:
  nothing is sent. Next to it, an **OpenAlex API key** (free, empty by
  default, in settings.json like the others, a password field): sent to
  OpenAlex only, as `api_key` of the same `OpenAlex` (`Settings::openalex()`).
- **Add paper** (⌘N, *Add…*): one sheet for a new paper and for a PDF added
  to a paper of the library (mockup of the layout: the PDF, the DOI with where
  it came from, the entry, the file). It replaces `papers add FILE.pdf
  --rename --copy --open`. Everything it reads is read-only and in the
  process, whatever the writer (`src-tauri/src/fetch.rs`, `input.rs`; papers-rs
  with the queries and the cache of papers, the app's user agent):
  - *Opened by*: a PDF dropped on the main window (Tauri drag-drop events,
    anywhere; dropped on the empty page of the paper in the details it is that
    paper's; or dragged from the Downloads panel, below), *Add…* / ⌘N, then *Choose…*, or a text pasted or typed in the
    field, which `classify_input` takes for a DOI or doi.org link (an arXiv id
    or the link of its page on arXiv or a mirror (ar5iv, alphaXiv) is first made its DOI, `arxivDoi` of `src/lib/arxiv.ts`), the path of
    a PDF (quoted, with escaped spaces, `file://`, `~`), a link to a PDF
    (downloaded), a link to a page, or BibTeX (the entry).
  - *A PDF*: `read_pdf_doi` reads its DOI as `papers add FILE.pdf` does (the
    DOI of its metadata; else of its text, if the title of that DOI is in the
    text; else a search of Crossref by the text) and fetches its entry; the
    field says where the DOI came from (*from the PDF*, *found by a search of
    the PDF's text*, *typed*, *from the page*, *from the link*, *none found*). *Read PDF again*
    goes back to what the PDF gives; another DOI typed and fetched replaces the
    entry. The BibTeX is a text to fix (folded when the entry has a DOI).
  - *The key shown is the library's*: an entry fetched (Crossref's key is its
    DOI) is shown with the key the library will give it, its key template as
    `--update-key` makes it, a letter after it when the .bib has the key
    (`library_key`, `writer.rs`: the template of the library's configuration
    through the built-in writer's `Config`, papers' default `{author}{year}` for
    a plain .bib; the keys taken are those of the .bib in the app's library).
    That key is in the text, so that what is written is what is shown, and no
    `--update-key` goes with the add; a key the user edits stays. Another
    *To* .bib makes the key again, while it is the one the sheet made.
  - *The same paper as one of the .bib*: when every entry is a paper of the
    .bib to add to already (`Incoming.same`, in that .bib; another .bib has its
    own copies, which are only noted), the sheet becomes *Same paper as KEY*
    (the key is a link: the sheet closes and the paper is selected) and
    compares instead of adding: a table of the fields that differ, *in the
    library | new*, a radio in each cell for the value to keep
    (`compare_entry`, `compare.rs`: papers-rs' two-way `Merge` and `FieldMerge`
    give the rows, so equal values by papers' normal form are not shown, and
    the type is a row, `ENTRYTYPE`). By default the library's value is kept and
    a field it lacks is filled in (papers' `keep`); *Keep library* and *Take
    all new* set every row. The tags (`keywords`), key and files of the paper
    are the library's and not compared (an edit keeps them). With a PDF: a
    paper without one has *Attach this PDF* (on), one with has *Also attach* /
    *Don't attach* (default); hidden without a PDF. There is no *Skip* / *Fill
    in* / *Update* here: the table and its two shortcuts replace them. With
    several entries, all of them papers of the .bib, the table is of the first
    and a note says that the others are kept as they are. A plain .bib has a
    link *Add it as a new paper* for a paper that only looks the same.
  - *The main button says what happens*, with a line next to it: *Add paper* (the
    PDF: moved, copied or linked); *Merge into KEY* (*2 fields, attach PDF*);
    *Attach PDF to KEY*; *Nothing to change*, disabled, when no row takes the new
    value and no PDF is attached. Writing, through the writer: the library's
    entry with the values taken (`merge_entry`; its key, tags, files and the other
    fields stay) is an edit (`replace_entry`: `papers edit KEY --from -`); with a
    PDF, `attach_pdf` (the edit, then `papers add --key KEY --attach PDF
    --move|--copy|--link`), as *A PDF for a paper that has none* below: a step
    of the history for each papers command, in the built-in writer and a papers
    command alike. Entries some of which are new are added by `add_bibtex` with
    `--on-duplicate skip`: the papers already there are kept as they are, and
    listed.
  - *Position and errors*: the sheet opens near the top of the window and grows
    downwards (it scrolls when taller than the window); the text of an error is
    selectable (it holds the link), and after a failed download *Open in
    browser* is the highlighted button (the app does not pretend to be a
    browser: no browser User-Agent).
  - *A journal article's link*: `journal_page` reads the DOI from the
    `citation_doi`, `prism.doi` and `dc.identifier` tags of the page
    (`papers_rs::fetch::html::page_doi`); when the page gives none or cannot
    be read (many publishers refuse programs), the DOI in the link
    (`link_doi`: after `/doi/`, `/content/`, `/article/`…, without the parts
    after it that name a view, `/full`, `/pdf`, `v4.full.pdf`), said *from the
    link*.
  - *The free PDF*: with a DOI (typed or from the page) and no PDF, the sheet
    looks for the free PDF as `papers fetch --pdf` does and downloads it
    (`fetch_free_pdf`, papers-rs' `fetch::freepdf`: the `citation_pdf_url` of
    the publisher's page, else the open-access locations of OpenAlex, the
    published version, then the accepted manuscript, then the submitted
    version, else arXiv for an arXiv DOI; a link that does not give a PDF
    moves to the next; the download is remembered by URL in papers' cache).
    The file goes into a temporary folder papers knows as a download, always
    placed in the library, as `download_pdf` places a link to a PDF typed in
    the field; a line under the PDF says what it is and where it came from
    (*Accepted manuscript, from repo.example.edu*), with *Open published
    version in browser* (its first refused link, as papers gives them) for
    an accepted manuscript or a preprint found after the published version
    was refused. The publisher's page is read with the user
    agent of `journal_page`, OpenAlex with the address and the key of the
    settings. While the search runs (*looking for a free PDF…*), the paper
    is not added (the main button is disabled); *skip* goes on without it.
    A PDF found after a skip, after the user went on to something else, or
    after the sheet closed, is attached to nothing: its temporary folder is
    removed (`discard_download`, a download of papers only). When no link
    gives a PDF (a challenge, a login page): *Open in browser* opens the first of the links to open (those
    tried, the publisher's page first when no published version was tried,
    where the user may have access), to download there and drop the file; it
    is the highlighted button, and the error says what each link answered.
  - *The file*: *Move*, *Copy*, *Leave in place* (papers' `--move`, `--copy`,
    `--link`), by default the `files` setting of the library (`default_files_mode`;
    move without one). papers 3.0.0b5 has no separate *rename*: `--rename` is
    `--move`, and a file placed in the files folder is always named by the
    library's name template, so there is no such checkbox. A plain `.bib` has no
    files folder: the PDF is linked in the `file` field where it is
    (`papers_core::with_files`), and the sheet says so; a downloaded file is
    refused there.
  - *Adding*: `add_bibtex` with the entry and `options.pdf`, `options.files`:
    `papers add ENTRY.bib --attach PDF --move|--copy|--link --on-duplicate …`
    (an entry that is a paper of the library is not added this way: see *The
    same paper* above). The paper is then selected, with its details.
  - *A PDF for a paper that has none*: the details have *Add PDF…* (and a click
    on the empty page, or a PDF dropped on it): the sheet opens on that paper's
    entry, its DOI in the field and the chooser of the PDF open. *Fetch* merges
    the fetched entry into the paper's text (*Fill in* or *Update*); the PDF's
    DOI is compared with the paper's and a difference told. `attach_pdf`: the
    changes of the text first (`papers edit KEY --from -`, its key, tags and
    files stay), then `papers add --key KEY --attach PDF --move|--copy|--link`
    (two steps of the history when both happen; a plain `.bib` makes one:
    `Library::attach_files`).
  - *Edit* in the details has the same *DOI* field and *Fetch*, merged into the
    text being edited (`merge_fetched`: papers' merge, the key stays), to review
    and save with ⌘S.
- **The command line tool**: the app ships `papers-rs` (papers-rs-cli of
  github.com/mathesislab/papers-rs, release) as a Tauri sidecar (`bundle.externalBin`, `papers-rs-cli` in
  `Contents/MacOS/` next to the executable: tauri-build copies it into
  `target.noindex/<profile>/`, where `papers-rs` is cargo's own); `scripts/sidecar.sh`,
  run by `beforeBuildCommand`, installs it (`cargo install --git … --rev`, the
  revision of papers-rs in `Cargo.lock`, `--locked`) into
  `src-tauri/binaries/papers-rs-cli-<triple>` (`build.rs` puts a placeholder
  there for `cargo check` and `cargo test`). Settings (General)
  and the app menu (macOS: *Install Command Line Tool…*, once installed
  *Command Line Tool…*, which shows it in the settings) install it as a link
  `papers-rs` → the binary in the bundle (`cli_tool.rs`) in `~/.local/bin`
  (macOS and Linux alike, created if missing; no password, no administrator
  prompt; not from an AppImage, which is mounted only while it runs). At
  start, the app points its link again if what it points to is gone (the app
  moved, or updated from 0.6, whose sidecar was `papers-rs`). If that
  folder is not in the PATH of the user's login shell (`$SHELL -lic`),
  Settings shows `export PATH="$HOME/.local/bin:$PATH"` and a button adding it
  to the startup file of the shell (zsh `~/.zshrc`; bash `~/.bashrc`, on macOS
  the profile it reads at login, `~/.bash_profile`; fish `fish_add_path` in
  `config.fish`; another shell: only the line) as a commented block, once and
  only on the click. The menu item says the same in an info dialog. Settings
  shows whether it is installed and where it points, with *Uninstall*; a file or
  link at the path that is not ours (a link to the app's `papers-rs`, whichever
  copy) is never replaced or removed. papers-rs is the same program as the
  built-in writer; papers (Python) can be installed alongside.
- **Any other `.bib`** is written by the app (`crates/core/src/write.rs`):
  only the edited entries are rewritten, the rest of the file stays byte for
  byte; the file is written to a temporary file then renamed, and not at all
  if it changed since it was read; the new text must load as the library
  reads it. Undo and redo: a stack of the changes of the session. Pasted
  entries whose key is in the file already are not added, but reported. A PDF
  added to an entry is linked in its `file` field where it is (JabRef's
  `:path:PDF`, the real path), not moved or renamed.
- **Delete, copy, move** (`remove_entries`, `transfer_entries`; both writers):
  - *Delete* removes the entries (`papers rm --keep-files`) and the files the
    user ticked (`remove_entries(ids, files)`), those that no other entry links
    to; they are deleted and kept in papers' history, so that undo brings them
    back (more than the history keeps, `history-size`, goes to the system
    trash). Built in, in one step of the history: `take_out` lists the files of
    the removed entries, those ticked are deleted through `Session::delete_files`
    (`assume_yes`: the app has asked already). A papers command has no command
    for some of the files of removed entries, so it is two steps, the files
    first (`papers file rm FILE... --key KEY...`, which removes the links of
    these entries and deletes the files nothing else links to), then the entries
    (`papers rm --keep-files`): undo twice brings both back. A move to another
    papers library deletes all the files of the moved entries the same way. A
    shallow library refuses to delete files (they are the pool's). A plain .bib:
    the entries are removed by the app's writer and the ticked files that no
    other entry links to are moved to the system Trash (recoverable by hand;
    never deleted for good: without a trash the files stay and the error says so).
  - *Copy to* / *Move to* another .bib: the entries are added by the writer of
    the target, as the entry is (tags and fields kept) without its `file`
    links, which are replaced by links to the files that are there (a link
    to a missing file is left out and counted). A papers target: one `papers add`
    of the entries with `--on-duplicate skip --copy`, so papers copies each PDF into
    its files folder, named by its template, in the same step. A plain .bib target:
    `Library::add_entries`, the PDFs linked where they are (real path). A paper the
    target has already, by key or, for papers, by its rule for the same paper, is
    not added, and not removed from the source: the notice says how many were
    already there (*Copied 2 papers to refs.bib, 1 already in refs.bib*).
  - *Move* is that copy followed by the removal of the papers added from their
    .bib: from a papers library to a papers library the PDFs go with them (papers
    never moves a file that belongs to another library, so they are copied, and
    the source's are deleted as in *Delete*: kept in the source's history, which
    undo brings back); the PDFs of a plain .bib source stay where they are, and so
    do those of a papers library moved to a plain .bib (the target links them).
    When the removal fails after the copy, the error says so and the library is
    read again.
  - Undo of a copy is one step of the target; of a move, one step of each .bib
    (the removal in the source, the addition in the target).
- **Undo and redo**: Edit → Undo and Redo (`⌘Z`, `⌘⇧Z`; Ctrl elsewhere): in a
  text field the field's own; otherwise the last change of a .bib file, through
  the commands `undo` and `redo` (papers' history for a papers library, the app's
  stack of the session for a plain .bib). The .bib is the one of the paper in
  front or shown, else of the library tab, else the only one; after a delete,
  copy or move, the one the app wrote until another paper is chosen. On macOS the
  menu items are the app's (`menu.rs`, which sends the field's undo to any other
  window); elsewhere the page catches the keys.
- **An edit of the BibTeX** of an entry keeps its key, tags and files, in
  either library, as `papers edit --from` does: an edit that changes them is
  refused. Tags have their own commands, files will too.
- Fields are saved with `⌘S`, not on every change: each papers write is one
  undo step and one git commit, and autosaving would write half-typed
  values. A tab with unsaved edits shows a dot, and closing it asks first.
- **Tags** are matched whole in the search: `tag:amoc` is that tag, `*` a
  wildcard (`tag:amoc*`, `tag:*amoc`); a plain word still finds tags
  loosely. A click on a tag in the sidebar adds it as a tag filter of the library tab (the core gets a `tag:x` term for it).
- **Nested tags**: a tag with `/` is under the tags before it:
  `climate/amoc` is under `climate`. Still one string in `keywords`, which
  papers writes as any other. `tag:climate` finds `climate` and the tags
  under it, not `climate-review`; `tag:climate/amoc` that tag and the ones
  under it. The sidebar shows the tags as a tree that folds, a parent
  counting the papers under it (a parent no paper has itself shows too);
  renaming a parent renames the tags under it, and the pinned tags and the
  search follow; a chip shows the whole tag, its parents dimmed.

**Done** (after 0.5.1, not released): exact tags; the writer
(`src-tauri/src/writer.rs`: the commands `writers`, `set_tags`,
`rename_tag`, `replace_entry`, `add_bibtex`, `remove_entries`, `undo`,
`redo`; errors `{ kind: "papers-missing" | "changed" | "failed", message }`;
`src/lib/library/writes.ts`); in the window, `write()` runs a write, says
its error or shows `PapersMissing.svelte`; Settings has the choice of the
writer of the papers libraries (built in, or a papers command with its path)
and tells how each `.bib` is written (`kind`: `papers-rs`, `papers`,
`native`, `papers-missing`). A papers library is edited as `papers edit KEY
--from -` does. Tags in the window: chips in the details (on
the paper, or the papers selected), the menu of a tag in the sidebar
(*Rename…* in place, *Pin to Key*), `1`–`9` toggle a pinned tag; nested
tags (the search, the tree, the rename of a parent, the chips). Tried in
the built app on a library of papers.

*Edit* in the details turns the BibTeX of the entry into a text to edit
(`⌘S` saves, `Esc` cancels; a change of key, tags or files is refused
under the text, `{ kind: "kept", what }`; unsaved changes ask before they
are lost, a dot on the paper's tab). *Add…* (`⌘N`): see *Add paper* above;
the papers already in the library listed first (`incoming`: the same DOI,
or the same title and year); for a papers library, what to do with them
(`--on-duplicate`: *Skip*, *Fill in*, *Update*), and a fetched entry takes
the library's key (`--update-key`); the `.bib` to add to when there are
several. The sheet as it was (a DOI fetched from doi.org, or BibTeX) was
tried in the built app, but for the choices on duplicates (tested against
papers in `writer.rs`); the import sheet is tested in `writer.rs` (both
backends, the command one against papers 3.0.0b5) and `fetch.rs` (recorded
answers), not yet tried in the built app.

**Next** (proposed, to confirm before starting; one agent each, in a git
worktree, merged one by one):

1. **Files**: detach a PDF (attaching one is done: *Add paper*), rename it by
   the names of papers (`papers file rename`, papers libraries only). (Delete,
   copy and move, and undo and redo, are done: *Delete, copy, move* above.)
2. **A manuscript's tag**, after these: the citations of a `.md` (`[@key]`),
   `.tex` or `.aux` tag their papers, and the keys not in the library are
   listed.

**Upstream** (perrette/papers, branch `v3`, not in a release yet): `edit
--from` (#117), safe writes (#119) and the smaller points (#121) are in
(pull request #123), with `--porcelain` and BibJSON (#118, pull requests
#125, #126), nested tags (#128) and the history without git (3.0.0b5).
To report: with `add --on-duplicate skip --porcelain`, a skipped entry has
no `existing` line (it is not returned as touched in
`_insert_entry_check`); and what the conformance suite found (below).

Towards the app's own writer for everything: papers-rs (below), once it
writes as papers does; then the app links it and needs no Python.

## papers-rs: a Rust port of papers

Decided with Mahé Perrette: a second implementation of papers, in Rust, with
the same output and the same files, so that both (and the app) work on the
same libraries and the same history; papers (Python) is the truth. It lives
in its own repository, **github.com/mathesislab/papers-rs**: the library
(`papers-rs`), the command (`papers-rs-cli`, `papers-rs`), the port of
pylatexenc (`latexenc-rs`), and papers' conformance suite (`spec/papers`, a
submodule of perrette/papers). What it follows of papers, the suite's
results, its speed and the standard both follow are there.

The app depends on it by git (`papers-rs = { git = … }` in
`src-tauri/Cargo.toml`): `Cargo.lock` pins the revision, which the sidecar's
command is built from too (*The command line tool*); a new version of
papers-rs comes with `cargo update -p papers-rs`. The app writes with it,
built in (*Writing*).

## Later (P2)

Merge duplicates; checks (missing DOIs, broken links, keys); saved
searches; full-text search of the PDFs; git sync of the `.bib` files (not
the PDFs) with a remote; RIS and CSL-JSON import and export; annotations
kept in the PDF.

## Later: adding papers without a browser extension

Done in the main window (*Add paper*, above): a DOI or an article URL pasted
in the sheet, the metadata from the DOI (the `citation_doi` tags of the page),
the free PDF as `papers fetch --pdf` finds it, else the page in the browser
and the PDF dropped on the window. Left:

1. *Add current page* in the panel (Safari and Brave tell their current URL
   through AppleScript; paste on Linux and Windows).
2. The PDF when the institution's network gives access (not only open
   access); *armed*: the app waits for the next PDF in `~/Downloads`
   (downloaded in the browser, with its login), checks its DOI, and opens the
   sheet with it.

## Feeds (P1, branch `feed-reader`)

The new papers of the journals, preprint servers, news sites and blogs
followed, in a *Feeds* tab beside the *Library* tab (⌘2, ⌘3): every item
comes in, filters and scores distil them, and a paper goes to the Add sheet
without its website (which stays one key away). Proposals and the checks
behind them: `docs/drafts/feeds-proposals.md`; mockup:
`docs/mockups/feeds.html`.

**Crates.** As papers-rs and core: a library, a program, the app.

- `crates/feeds` (UI-free, no .bib): subscriptions, fetching (conditional
  GET, one request at a time per host), parsing (`feed-rs`, with the fixes
  of paper-feeder: Copernicus bylines, Wiley author blobs, the DOI from the
  guid, `prism:doi` or the link), sweeps (Crossref by ISSN, OpenAlex
  queries, arXiv), merging, abstracts from Crossref or OpenAlex by DOI,
  the paper behind a post, interests, rules, scores, triage, the store.
- `crates/feeds-cli` (`feeds`, package `papers-feeds-cli`): subscribe,
  edit, fetch, list, show, find, mark, prune, the interests, rules and saved
  views, `opml import|export`, `config` (`keep-days`, `lookback-days`), the RSS
  and HTML digest: paper-feeder's job, which it replaces. The APIs are asked
  with `--mailto` and `--openalex-key`, else papers-rs's `PAPERS_MAILTO` and
  `OPENALEX_API_KEY`. `--dir` (else `FEEDS_DIR`, else `papers-feeds/` in the
  data folder) is the folder; not the app's while it runs, nothing locks it.
  `--library <file.bib>` (repeated) indexes a library for the library part
  of the score, `like:` and the nearest papers of `show`.
- The app (`src-tauri/src/feeds/`, `src/lib/feeds/`): the tab, *In
  library* (core's `Identity`), the Add sheet, the settings.

**The query language** of the library works on feed items too: the parser
and the matcher take a `Record` (the searchable texts of anything: title,
authors, year, journal, abstract, keywords, DOI, the `has:` names, and named
facets such as `kind:`, `src:`, `is:`, `prof:` and number ranges such as
`score:50-`), which a library entry and a feed item each make. A module of
core with no .bib types: `Record::new(title)` and its builder methods
(`.authors`, `.abstract`, `.facet(name, values)`, `.number(name, x)`, ...),
`Query::parse(text, Schema { facets, numbers })` (an undeclared name is a
word, as in the library), and `record.check(&query, matching)`, the
`Marks` to highlight when it matches. `abs:` searches the abstract (the
library's too); plain words do not, which would change the library's hits.
A facet takes a whole value, with `*` wildcards; a number takes `2-5`,
`3-`, `-2`, and `3` is `3-`. Any filter takes alternatives between commas
(`src:tc,"Nature Geosci"`, `y:1990-2000,2015`, `-kind:news,blog`), not a
plain word: a `Term` holds its patterns, any of which matches (each one
that matched marked), no OR node; without a comma a term is as before, and
the words of an alternative are a phrase. `anyOf` (`src/lib/query.ts`)
writes such a filter, a value of anything but letters, digits, `_`, `.` and
`-` quoted (a quoted tag or facet value is the same value, its `*` a
wildcard); `queryTerms` reads a query's terms as the core's tokens do.

**A subscription** follows a `Feed`: an RSS/Atom `url`, a Crossref `issn`
(works indexed since the last sweep, created at most the lookback, 14 days,
before it: Crossref re-indexes old works), or an `openalex` filter
(`type:article`, published at most the lookback before the last sweep:
`from_publication_date`, as OpenAlex's `from_created_date` needs a paid
plan; the works it lists again are the items they were, found by their
id and DOI, so none is new twice; the key helps, raising OpenAlex's small
daily budget without one). The APIs are asked
with an `Access { mailto, openalex_key }` from the settings, each sent only
if set; Crossref is paced to 3 requests a second with an address.

**An item** is one paper or post, from every source that listed it. Merged
by the DOI, then the arXiv id, then Crossref's `has-preprint` /
`is-preprint-of` / `is-version-of` (EGUsphere → TC; the review comments
`-RC1`, `-AC1` and supplements dropped), then, for an entry of neither DOI
nor arXiv id, its page (`page_key`: the link without scheme, fragment,
trailing slash or tracking parameters; not a home page, nor a page a feed
links two of its entries to: two news feeds of one site list an article
once), then the title (Jaccard ≥ 0.9
among the same first author and year ±1; never a post with a paper). Its
kind is the subscription's (journal, preprint server, news & press, blog),
corrected per item. After a fetch, each paper's DOI is looked up once in
Crossref (abstract, authors, relations), and in OpenAlex for an abstract
Crossref lacks (no key needed): those whose feed gave no abstract or a
teaser (< 300 characters) first, 50 per fetch; the item the reader shows is
looked up at once (`feeds_look_up`). The abstract looked up wins over the
feed's text (a teaser, a plain-language summary); an issue line ("Science,
Volume 394, Issue 6823, Page 556-561, October 2026.") is no abstract. A post links to its papers
(`links: [Linked { doi, confidence: high|low, via: feed|page|title }]`; `search`
before, still read): a
labelled block of the feed or of its page first (Futurity "Original Study
DOI", ScienceDaily "Journal Reference", phys.org "More information", Eos's
closing "(Journal, doi)"), else the DOIs and publisher links of the first
paragraphs (not the references, sidebars or the page's own or a news DOI),
else the title in Crossref (`by_title`); up to 3, marked low confidence when none wins.
A linked DOI that is not an item becomes a paper of the post's source; it
then shows *Covered by*. Each entry keeps where its data came from
(`origin`: `feed`, the text of a feed, or `work`, Crossref's or OpenAlex's
work of a sweep, a lookup, a post's paper or a search), whatever it was
fetched under (`source`: a subscription, `lookup`, `search`); `src:` and the
sidebar's sources are the subscriptions alone. `items.json` has a `format`
(3), and a folder of before is brought up to it once, when it opens: its
entries given their origin, its pages read kept by their URL (`page:`, not
the post's id, which merging leaves behind), the items of one article's page
(merged before pages were compared) made one. phys.org answers a program with a Cloudflare
challenge (403), so its pages give nothing.

**Triage**: new → seen → starred, removed or added (`starred` was
`shortlisted`, `removed` was `dismissed`, both still read in `state.json`).
Keys: `j`/`k`, `s` star (an added item stays added), `x` remove, `m` read, `o`
open, `a` add, `f` find the paper of a post. The actions on an item are also in its details and the menu
of its row.

**The tab** (`src/lib/feeds/`: `FeedsView`, `FeedsSidebar`, `FeedTable`,
`FeedDetails`, `Facts`, `SubscribeSheet`; the pure parts in
`filters.ts`, `items.ts`, `actions.ts`, `kinds.ts` (the kinds
of items and subscriptions, each named once), `subscriptions.ts` (their
groups, a feed in a line, whether one is followed already: the Subscribe
sheet and the settings subscribe alike, with the title) and `columns.ts`
(the columns of the list, the Search tab's too), tested by
`scripts/feeds.test.ts` and `scripts/actions.test.ts`; the
list and the details, shared with the Search tab, in `src/lib/list/`:
`ItemList` the rows, the selection, the item read or shown, the keys that
move, open and add, the triage a key toggles, `ItemPane` the table, `Reader`,
the details and the splitter, `ActionButtons` the buttons of the details,
`tab.css` the frame of the two tabs, `tab.ts` what the window gives both
tabs alike through the context: the switch of the tabs, *beside*, the
panes' widths, the interests' colours, the Add sheet, a paper shown in the
Library tab):

- *Sidebar*: Views (Unread `is:new`, Starred `is:starred`, Snoozed, Added,
  All · *N days*: the keep-days of the settings), Kinds,
  Interests (those some items reach), Sources grouped by kind (the sweeps of Crossref and OpenAlex
  apart; a group folds). A view shows the number of its items; a kind, an
  interest, a source or a group of them the number of its unread ones (none:
  no number), the total on hover (`counts.unread`, `counts.total`: every
  item not removed, whatever the search). A source's menu (right-click) sets its
  kind (*Source Is*), fetches it alone (*Fetch This Source*) or ends it
  (*Unsubscribe…*, asked first; its items stay until they are old); the
  *Sources* header opens the Subscribe sheet. A click chooses one of a group, a second
  lets go; `⌘`-click (Ctrl elsewhere) adds one to the choices of its group,
  or takes it out (the views: one). As the library's tags, the choices
  are filters of their own, a chip per group with an × (`Source: TC, GRL`
  with several); the backend is asked for a term per group, any of its
  choices (`is:new kind:preprint prof:"Ice sheets" src:"The
  Cryosphere",GRL`; the query is the whole of the tab's choices,
  `queryOf`), then the typed text; `Feeds::view` leaves the removed items
  out unless the query has an `is:` term on `removed`. No kind chosen: every kind (papers and posts
  together; the *Papers | Posts | All* of before is gone, a source of posts
  chosen showing nothing under *Papers*). The choices,
  the sort, the search and the groups unfolded are kept in the layout
  (`feeds.filters`; a file without it takes the defaults; the single `kind`,
  `interest` and `source` of before become groups of one, the view
  `shortlist` of before `starred`).
- *Saved views*: as the library's saved searches (above), the + next to the
  search and a *Saved views* section at the top of the sidebar, each with its
  count (`counts.views`, from the backend). One keeps `queryOf` and the sort
  (`feeds_set_saved_views`, in the feeds' `config.json`, so the CLI's
  `--saved` takes them too). A click takes the query apart (`decompose`, pure and
  tested: its first `is:` of a view, `kind:`, `prof:` and `src:` terms, not
  excluding, become the choices, the rest the text typed; `queryOf` of it is the
  same query) and shows it with its sort; the one shown is selected
  (`sameQuery` and the sort).
- *List*: virtualised as the library's table: a mark (★ starred, ✓
  added, the kind of a post or preprint), the score (`ScoreBars`: two thin
  bars one over the other, each filling the cell's width from 0 to 100 over
  a faint track, the keywords on top in the accent, the library under in the
  library's green; a part missing an empty track, both tinted red when
  vetoed; on hover *Score 72 · keywords 72 (ice sheet, AMOC) · library 41*,
  *Excluded: Georgia*, or on a line of its own *No interests yet: add them
  in Settings → General → Score*), the title (bold
  while new, muted once seen), authors, journal or source, age, badges (*in
  library*, *preprint* or *has preprint*, *N news*, *→ paper*, the interests
  reached). A simple row has the bars too, smaller, before its badges.
  Sorted by score or newest (the headers, or the count above the list,
  which goes through them). The *Similar* column of before is gone: in a
  layout that saved it (Feeds or Search), the Score column takes its place
  and width, unless the score is shown too (then it is left out:
  `similarAsScore`); a sort `like` saved is the score. Click, ⇧-click and ⌘-click select as in the library; the keys act
  on the selection. An item triaged here stays in its place until the
  filters change (`mergeRows`), so that marking items seen in *Unread* does
  not make the list jump under the cursor (but for a mark of many, *Mark
  as Read* or its ▾, or ⇧Space, whose items leave the list where they no longer
  belong); a removed item goes, the next
  selected. A ☆ at the start of a row stars it (*Starred*), or unstars it.
  The actions on items are one table (`actions.ts`: `itemActions` open, add
  and star, the Search tab's too, the star in each tab's words; `feedActions`
  those and the triage), which
  the keys, the row menu, the selection bar, the buttons of the details and
  *Later ▾* read in both tabs, each named one way (*Mark as read* or *Mark as unread*, *Star* or
  *Unstar*, *Remove* or *Restore*: a toggle says which way it goes; marking
  read above 50 asks first, and says *Marked 12 as read*). With several rows
  selected, a bar above the list marks them read or unread, stars,
  removes or snoozes them; *Mark as Read* marks the new items of the list,
  and its ▾ the list, the items older than 1, 3 or 7 days, or those above. The row menu's
  *Source Is* sets the kind of its subscription (Journal, Preprint Server,
  News & Press, General), which its items take at once.
- *New items at once*: what a fetch brings, in the background (polling) or
  asked for, comes into the list as soon as it is read (`feeds-changed`).
  The items first fetched since the list was last shown (`found`, after the
  layout's `feeds.shown`, which each answer moves on) are shaded in the
  green of the tab, the shade fading over 5 s (`fetchedSince`); the first
  time, none. ⌘R lets go the items triaged here, which leave where they no
  longer belong, and sorts the list again, without fetching.
- *Reminders*: `z` (*⏰ Later*) snoozes items 1, 3, 7 or 30 days (out of
  *Unread*, in *Snoozed*, back as new at the start of that day); `u` keeps
  them unread (a reminder due now). A due reminder is first in the list,
  with ⏰, and is not seen by being shown; marking it read (or any triage)
  clears it. The triage's `remind` (`is:snoozed`, `is:reminder`).
- *Reading*: by default a click or Enter opens the item over the list, its
  row pinned at the top (▾); Esc, the row or *Back to the list* at the end of
  the item goes back to the list, where it was,
  and ↑↓ go through the items. *Details beside the list* (the switch
  `feeds-beside`: the settings, Window → Feeds Details Beside the List) shows
  them beside it instead, in both tabs.
- *Seen when opened*: an item becomes seen when its details are opened (a
  double-click, Enter; read in place, each item the keys move to) or its
  page; one only selected stays new, its details beside the list or not.
  `⇧Space` (and the row menu's *Mark All Above as Read*) marks the new items
  above it seen, for titles skimmed.
- *Details*, to read: the buttons, the status in words, the title,
  authors, journal and date, then a paper's abstract marked by the query and
  the interests (*Summary from the feed* until Crossref or OpenAlex gives
  one; looked up 300 ms after it is shown, once per item), *Why it is here*
  (the score; the exclude that vetoed it; the keywords part, then each
  interest's scaled score and terms; the library part), its free PDF (`pdfOf`, asked 300 ms
  after it is shown, once per item), versions (*preprint in library → Add
  would replace it*), *Covered by*, *Seen in*, and last, set apart and
  quieter, *Similar in your library* (the 3 nearest papers
  of the library, each with its authors, year, journal and cosine, shown in
  the Library tab on a click). A post's HTML (`safe_html`, ammonia: its
  text, links and images, an image's title under it), then its linked papers as
  cards (Add by the DOI, Star, Show paper), *Find linked paper*
  (`findPapers`). The list's columns are moved, shown or hidden and resized
  as the library's (above; each header has a least width that fits its name
  and sort arrow).
- *Add*: the library's Add sheet, opened over the Feeds tab with the item's
  DOI (an arXiv id as its DataCite DOI, `10.48550/arXiv.…`) fetched at once
  (`initial`), its free PDF looked for unless added without one. After
  adding, the Feeds tab stays in front (from the library, the paper is shown
  in the Library tab, as before) and the item becomes *added*. A post adds
  its linked paper.
- *Fetch*: by the polling (a setting) and on `⇧⌘R` or ↻, never by opening
  the tab; the ↻ button says how long ago the last fetch was (*↻ Fetch 8
  min*). In two phases: the feeds read (the list shown at
  once), then the lookups of Crossref and OpenAlex (*Looking up in Crossref
  and OpenAlex…*), the rules applied at their end; the `feeds-fetching`
  event says the phase (`reading`, `looking-up`, `done`), the
  status line the last fetch (*fetched 8 min ago · 12 new · 3 not modified ·
  1 failed*, the failures listed on hover and click); `feeds-changed` reads
  the list again. That event alone does after a change, here or elsewhere
  (a triage, a fetch, papers found, a subscription): the tab asks for the
  list itself only when its filters change or on ⌘R, and the phase
  event alone says whether a fetch is under way.
- *Subscribe* (the button): a feed URL, a Crossref ISSN, an OpenAlex
  filter or *Words*, with the kind of its items (the user's choice, Journal
  by default), or one of the suggested subscriptions in their groups (those
  followed marked ✓, a − next to it to unsubscribe at once); fetched when
  the sheet closes. *Subscribed* lists the subscriptions in the sidebar's
  groups, each with its feed and −; one ended in the sheet stays listed, to
  subscribe to again as it was (title, kind, journal, pages, boost). *Words* (`ice sheet AND
  (tipping OR collapse)`) are the OpenAlex filter
  `title_and_abstract.search:<words>` (`wordsFilter`: their commas, which
  would end the filter, and runs of white space as one space; OpenAlex's
  AND, OR, NOT, quotes and parentheses work), a sweep as any filter's,
  titled as the words.
  *From your library*, the first group of *Suggested*: the journals of the
  library's papers (below), each with its count (*23 papers*), shown at
  once and filled in as their lookups come (*looking up…*, one at a time
  while the sheet is open); one without an ISSN found says so, without a
  Subscribe. *Search journals* beside the filter of *Suggested* (and Enter
  in it): OpenAlex's journals of the text (`search_journals`, 10 at most),
  each with its publisher, ISSN and works, as a group *Journals matching
  "…"* at the top. A journal of these two groups (not of the suggested
  list, which has its feeds) is subscribed to by the feed its home page
  links to (`site_feed`: the page, OpenAlex's `homepage_url`, else that of
  the journal of its ISSN, `sources/issn:`, looked up once as the names
  are, read with the page user agent of the Add sheet; its `<link
  rel="alternate" type="application/rss+xml">`s and Atom's, resolved
  against the page's address after its redirects), titled as the journal,
  and the sheet says so. The journal's feed is read before it is
  subscribed to: the one whose link's `title` names the journal (its title
  folded, as `journal_key`, among the words), else, of the first 3 in the
  page's order, the first whose own title names it (AMS's page links to its
  news first). When its site or that feed refuses (an error status, no
  answer: *Its feed refused: HTTP 403*, Cambridge's), what it links to is
  no feed, or it links to none, nothing is subscribed: the journal's row
  says why, with *Open its site* (in the browser: the user finds the feed
  and pastes it as a Feed URL) and *Follow in Crossref* (its ISSN swept);
  without a home page, *Follow in Crossref* alone. When feeds were read but
  none names the journal, the first is offered as *a feed that may not be
  the journal's* (its title), with *Subscribe to it* beside the other two.

**Interests**: named profiles of weighted terms (paper-feeder's: a term in
the title counts twice, `ice sheet` matches `ice-sheet`, an exclude vetoes),
each a view sorted by score. In `config.json`: `interests` (`name`,
`include` of `{term|pattern, weight, label}`, `exclude` of
`{term|pattern}`, `min_score` 3) and `title_boost` (2). Scores are
computed when asked, not stored (a `RegexSet` per interest, one pass per
text): an edited interest or an enriched abstract counts at once.

**Boost**: `boost` of a subscription in `config.json` (a number, 0 and left
out by default), paper-feeder's `score_boost`: "cites my work" is partial
credit, so that a citing paper needs only a weak topical match. It is added
to each interest's score of the items the subscription lists, a veto
excepted (the score stays 0); it counts with no term matching too. An item
that several subscriptions list takes the strongest boost, not the sum. It
is part of the score wherever the score is used (`score:`, `prof:` through
`reached`, the sort, the rules, the digest's `score:50-`). Set in the
settings (a field of the subscription's editor), by `feeds subscribe
--boost N` or `feeds edit <id> --boost N`; `feeds subscriptions` shows it.
(paper-feeder's `score_boost: N` is `boost: N`; its `always_include` a rule
`{when: src:"<subscription title>", then: star}`. The one-time import
of a paper-feeder setup, `feeds import-paper-feeder`, is gone.)

**Saved views** (`views.rs`, `SavedView`): `{name, query, sort}` in
`config.json` (`views`, `searches` before and still read; in the order of
the sidebar; `Feeds::saved_views`, `saved_view` by a name in any case,
`set_saved_views`, which refuses a blank name or one given twice in any
case: `Error::View`). The query is the whole of the tab's choices (below);
removed items are left out unless it has an `is:` term on them, as the
app's and the CLI's lists. `Feeds::view` counts the items each one shows
(`counts.views`, by name), whatever the request. CLI: `feeds views [--json]`
(`searches` also), `views add NAME QUERY... [--sort score|newest]` (in
place of the view of that name; a view's sort `like` of before is read as
`score`), `views remove NAME`, and `--saved NAME` on
`list` (its sort unless `--sort`) and `digest` (no default `score:50-` then),
with the query typed too.

**Rules**: `{when, then}`, a query of the feeds and `star` (`shortlist`
before, still read), `remove` (`dismiss` before, still read) or `seen`
(`prof:amoc score:80-` → star, `t:editorial` → remove). They act on the items a fetch brings, the first that matches
deciding, never on an item with a triage.

**Likeness** (*Similar in your library*): how close an item is to the
library. Core's `Likeness::build(docs)` indexes the papers (`Doc { id,
title, abstract, keywords }`; `Likeness::of(&Library, skip)`, the papers
of the .bib files of `skip` left out): the folded words
of the search, without stopwords, numbers and words of fewer than three
letters, a plural's `s` dropped; a word weighs `(1 + ln tf) · idf` (idf
smoothed, `ln((1+N)/(1+df)) + 1`), a word of the title or a keyword counting
twice; the vectors of length 1, in an inverted index (each word's papers and
weights). `like(title, abstract) -> Like { score, scaled, nearest }`: the
cosine of the item with each paper that shares a word with it (the words no
paper has count in its length), `score` the mean of the best 5 (fewer in a
smaller library) × 100, 0–100 (rarely above 40 in practice), `nearest` the
best 3 ids and cosines, `scaled` the score over the index's reference × 100,
at most 100. The reference (`Likeness::reference`), computed once per build,
is the median score of the library's papers, each by its title and abstract
(as an item is scored) against the others, itself left out of its best
cosines; at most 500 papers count (`SAMPLE`, evenly spaced from the first),
so that a large library is indexed quickly. An item as close to the library
as its typical paper is to the rest scales to 100; with a reference of 0
(a paper alone) any likeness is 100. The feeds crate
knows no .bib: the facts of the library are given to the handle,
`Feeds::set_library(Arc<LibraryFacts { likeness, identities }>)` (the index,
none for an empty library, and core's `Identities` of its papers, kept with
the library), and computed when asked as the scores are: the library part
of the score (below), the number `like:` of the query (that part; none
without an index: `like:` then matches nothing), `Feeds::like(item)` for the
nearest, and the rules at a fetch (`like:90-` → star). A library of 2,353 papers (titles; one abstract) is indexed in
5 ms (release); an item with an abstract is scored in about 16 µs, a view of
5,000 items in about 80 ms.

**Score** (`rating.rs`, `Rating`; a folder's `Scoring`, of its settings
or given by another folder): one score of an item, 0–100, wherever a
score is used: the rows (`ScoreBars`) of the Feeds and Search tabs, the sort
by score (then the newest), `score:` in the query and the rules, the
digest. Two parts, each 0–100:

- *keywords*: the best interest, scaled: `min(100, 50 · score / min_score)`
  (`Score::scaled`; its `min_score` is 50, twice it or more 100, linear from
  0; a `min_score` of 0 makes every item 100). None without interests.
- *library*: the likeness scaled by the library's reference,
  `min(100, 100 · like / reference)` (core's `Like::scaled`, above). None
  without an index.

The mode (`ScoreMode`, `score` in `config.json`, set in Settings → General → Score)
takes them: `higher` (the default: the higher of the parts there are, so
the library alone without interests), `keywords` or `library` (0 without
that part). An exclude of any interest vetoes the item: the score and both
parts are 0 (`excluded` names its term or pattern; an interest's own score
in another interest is untouched, and `prof:` is as before). `like:` is the
library part, vetoed or not as shown. The thresholds of `score:` were the
raw best score before (`score:3-`, an interest's `min_score`), and are now
0–100 (`score:50-`); rules written before are not converted.

**The feeds' query**: the facets `kind:` (paper, preprint, news, blog),
`is:` (new or unread, seen, starred, removed, added, editorial,
`inlibrary` with the library's facts; `is:shortlisted` of before is a value
no item has), `src:` (a subscription's title or id),
`prof:` (the interests whose `min_score` the item reaches), and the numbers
`score:` (its score, 0–100) and `like:` (the library part of it, with an index); an item's record is its title, the family names
of its authors, year, journal, summary (`abs:`), DOI, `has:abstract`,
`has:doi`. `Feeds::view` gives the rows a query passes, sorted
newest or by score (`Sort::Score`, `like` of before read as it), each with its score and its parts (`Row.rating`), its scores in the interests, the terms that matched and its
title, authors and abstract marked (the query's words and the interests'
terms), and the counts of the sidebar: as the library's, over every live
item (not removed) whatever the query, by `is:`, kind, interest and
subscription. Removed items are rows only if the query names them
(`is:removed`, `-is:seen,removed`: core's `Query::names`), decided once
by the view for its rows and for each saved view; the page asks for the
query of its choices alone.

**When**: on ⇧⌘R and ↻ (never on opening the Feeds tab), on
*Fetch This Source* (`feeds_fetch` with `only`: one subscription, which leaves the last
fetch's summary as it was); polling in the background is a setting (off by default: the app sends
nothing unless asked): a thread looks each minute, the settings read each
time, and fetches when the last fetch is older than `feeds_poll_minutes`. The page of
a post is fetched when the post is selected or on `f`, or at fetch time for
a subscription marked so.

**Store**: JSON in the app data folder, `feeds/` (the subscriptions and
interests, the items, the triage state, the ETags and the last sweeps, the
lookups made, the journals looked up in OpenAlex), never the .bib. An item no feed lists goes after `keep_days`
(90), on opening and after a fetch; starred and added stay.

**Settings**: the *Feeds* tab of the settings window
(`src/lib/settings/FeedsSettings.svelte`): the subscriptions (each with its
kind, feed and last outcome; added by a feed's URL, an ISSN or an OpenAlex
filter, or from the suggested list, by group; edited: title, kind, journal,
fetch pages, boost; removed), OPML import and export (sweeps as outlines of their
own type, `crossref`/`issn` and `openalex`/`filter`, the kind in
`category`), the rules (edited, then saved together), the days kept, the lookback, background polling (the command line does
the OPML, the days kept and the lookback too: `feeds opml import|export`,
`feeds config keep-days|lookback-days`). Polling is in
`settings.json` (`feeds_poll`, false; `feeds_poll_minutes`, 60, 5 at least),
the rest in `feeds/config.json`. The *Score* tab
(`ScoreSettings.svelte`, between Feeds and Search): the score's mode
(radios: *Higher of both*, *Keywords only*, *Library only*; `score` of
`feeds/config.json`, saved at once), *Similar to* (the library's .bib files
with checkboxes, all ticked at first: `similar_skip` of `settings.json`, the
unticked ones as `bibtex` names them, so that a .bib added later is ticked;
a .bib removed from the library leaves it too; saving it reloads the
library and builds the index again), then the interests and the title boost
(edited, then saved together: `feeds_set_settings` refuses an interest that
does not compile, with its message). The two tabs share the feeds' settings
as saved (`FeedPrefs`, `settings/feeds.svelte.ts`): each saves its part over
them, not over a stale copy of the other's.

**The switches** of the main window (`Toggle`, `src-tauri/src/toggle.rs`,
`src/lib/toggles.ts`): `feeds-tab`, `search-tab` and `feeds-beside`, in the
settings' Feeds section and the Window menu (*Show Feeds Tab*, *Show Search
Tab*, *Feeds Details Beside the List*, ticked while on; the id of each item
is its switch). `toggle(toggle) -> bool` reads one, `set_toggle(toggle, on)`
sets it, tells every window (the event `toggle`, `{toggle, on}`) and the menu
follows (`menu::sync`, from all three). In `settings.json` as `feeds_tab`
(on), `search_tab` (on) and `feeds_beside` (off). A tab hidden: the main
window has the Library tab alone (without the switch, both hidden), and
Window → *Feeds* (*Search*) is off. What the settings window does not set
(the pinned tags, the library's saved searches, the polling, the switches) is
one flattened `Elsewhere` of `Settings`: the file keeps its keys, and its
*Save* keeps that part as it is (`save_settings`).

**The suggested list** (`papers_feeds::suggested`, for the climate and the
Earth's surface): Copernicus (TC, CP, ESD, GMD, BG, ACP, OS, NHESS, ESSD,
EGUsphere as preprints), Nature (Nature, Nature Geoscience, Nature Climate
Change, Nature Communications), Science and Science Advances, AGU (GRL, JGR
Oceans, Atmospheres, Earth Surface, AGU Advances, Earth's Future, Reviews of
Geophysics: Wiley's `feed/<eISSN>/most-recent`), Journal of Glaciology and
Annals of Glaciology (Crossref by ISSN: Cambridge's feeds refuse
programs), Journal of Climate (AMS's feed), arXiv physics.ao-ph and
physics.geo-ph, Futurity, ScienceDaily (Climate; Earth & Climate), Eos,
Carbon Brief, RealClimate. Each answered one GET with a browser's user
agent (October 2026); left out: PNAS (its feed answers 403), ESSOAr (no
feed, no ISSN, not a source of OpenAlex), Futurity's categories (404).

**The journals of the library** (`papers_feeds::library_journals`): the
`journal` field (else `journaltitle`; core's `Library::field`, braces and
LaTeX commands out) of the library's papers, counted by the title folded
(`journal_key`: braces, case, accents, punctuation, spaces), each written
as most of its papers write it, with the ISSNs of their `issn` fields; those
of 3 papers or more, the most papers first, 15 at most. Each is followed
(`Journals::follow`) by the suggested list's subscription of the same title
(folded) or ISSN (a sweep's, the electronic ISSN of Wiley's feeds), else by
a Crossref sweep of the ISSN its papers give, else it is looked up
(`Journals::look_up`): OpenAlex's `sources?search=NAME&filter=type:journal`
(10 at most, with the key and address when set, as every request of
OpenAlex), the first result whose `display_name` or one of its
`alternate_titles` folds to the name, one with an ISSN first: its ISSN-L
(else its first ISSN), every ISSN, `host_organization_name`,
`homepage_url`, `works_count` (`Journal`); the suggested list's
subscription again if one of those ISSNs or the title is the list's. What
OpenAlex answers, found or not (null), is kept by the folded name (the
journal of an ISSN by `issn:` and the ISSN) in the feeds folder's
`journals.json`, so a journal is asked for once; a request without an
answer is not kept.

**The app's commands** (`src-tauri/src/feeds/`: the commands in `mod.rs`,
a `Folder` of feeds, the fetches, the rows and details, the Add sheet's
discovery; the contract `src/lib/feeds/api.ts`): `feeds_fetch`, `feeds_last_fetch`, `feeds_view`,
`feeds_item`, `feeds_triage`, `feeds_find_papers`, `feeds_pdf`,
`feeds_subscriptions`, `feeds_unsubscribe`,
`feeds_update_subscription`, `feeds_suggested`,
`feeds_library_suggested` (the journals of the library, `{title, papers,
follow}`, at once: `follow` is the crate's `Follow`, `{by: "suggested",
...the suggestion}`, `{by: "journal", ...the journal}`, `{by: "unknown"}` or
`{by: "pending"}`),
`feeds_lookup_journal(title)` (the `follow` of a pending one),
`feeds_search_journals(text)`, `feeds_journal_feed(journal)` (`{homepage,
feed}`: `feed` `{site: "found", url, title}`, `{site: "other", url,
title}`, `{site: "refused", reason}`, `{site: "feedrefused", url,
reason}`, `{site: "notafeed", url}`, `{site: "nofeed"}`, or null without a
home page; nothing subscribed),
`feeds_subscribe(feed, kind, title?)` (a feed as the crate writes it:
`{url}`, `{issn}` or `{openalex}`, as a subscription's `feed`),
`feeds_import_opml`, `feeds_export_opml`, `feeds_settings`,
`feeds_set_settings`, `feeds_saved_views`, `feeds_set_saved_views` (refused
for a blank name or one given twice; a change of the journal, as the
others); the events
`feeds-changed` (a fetch, a change, papers found) and `feeds-fetching`
(true, false). The feeds of `app_data_dir/feeds` are opened at the first
command. *In library*: a row's and the details' library entries of the same
paper (core's `Identity`: the DOI, or the title and year), `versionInLibrary`
those of another version's DOI; `is:inlibrary` in the query, the counts and
the rules. *Similar in your library*: the index of the library's papers
(`Likeness::of`, the .bib files ticked under *Similar to*: `similar_skip`
left out) is built on a thread of its own after every read of the library
(`load`: at the start, when a .bib file changes, after a write or a save of
the settings), with their identities (`Library::identities`, built
once per library, given at once, with the index of before till the new one
is built), given to the feeds (`Folder::set_library`, numbered:
a build that ends after a newer one is dropped; no index without a paper to
index: an empty library, or every .bib unticked) and to each copy a fetch
opens, so that the rules use them, then `feeds-changed`; rows and the
details have the score and its parts (`score`, `keywords`, `library`,
`excluded`), the details `nearest` (`{id, key, title, subtitle, cosine}`).
A fetch runs on a copy of the
feeds opened from the folder, so the tab reads and triages meanwhile: the
changes made while it runs are applied at once, kept, and applied again to
the fetched copy, which then takes the place of the feeds. `feeds_fetch`
answers once the feeds are read; what follows runs on a thread of its own,
holding the work on a copy. One fetch at a time: a second fetch of every
subscription (the tab opening while polling fetches) waits for the running
one's feeds read and answers that summary, any other fetch waits for the
whole of the running one; finding the papers of a post works on a copy too,
after a running fetch. The requests: one `Network` of the crate's (a
browser's user agent) paced per host (`Pacing::polite`) for every command,
made at the first ask and again once the settings change the address or the
key; Crossref and OpenAlex asked with the settings' address and OpenAlex
key, each only when set. The last summary and each subscription's last fetch (when, its error)
are kept in `app_data_dir/feeds-fetched.json`. `feeds_pdf`: OpenAlex's
`works/doi:` locations (the published or accepted version's PDF, else its
page: open; only a preprint's: preprint; licence and host), arXiv's PDF as
the last resort, once per DOI a session.

**PDF**: the Add sheet's (OpenAlex locations, `citation_pdf_url`, arXiv);
one paper at a time, when asked.

**Commits**, in order: the plan (this); core: the query over a `Record`; the
main window as `LibraryView` under a tab bar; feeds: items, parsing, merging,
store; feeds: sweeps, abstracts, the paper of a post; feeds: interests, rules,
scores; feeds-cli; the app's commands and settings; the Feeds tab; Review
(removed since: the details and the row menu act on an item); *Similar in your
library* (core's index; `like:`, the sort, `--library`; the app and the tab).

## Search (P1, branch `feed-reading`)

A fourth tab, *Search* (⌘4; hidden by the switch `search-tab`, Window →
Show Search Tab): OpenAlex's works searched as a search engine of papers
does, to find a paper and add it.

**The query** is the app's (core's `Query::written` gives its terms as
typed), with a *Year* field appended as `y:`. In OpenAlex's terms
(`crates/feeds/src/search.rs`, `ask`, pure and tested): the words and
"phrases" are the full-text `search` (`-word` a NOT); `t:`, `abs:` and `a:`
the title, the abstract and an author's name as written (`title.search`,
`abstract.search`, `raw_author_name.search`, alternatives an OR); `y:` the
years (`2000-2010`, `2000-`, `-2010`, `2005`, `201` the 2010s); `j:` a
journal, looked up by its name (the one whose title is the name, else
OpenAlex's best); `doi:`; `cites:` and `citedby:`, the works around a work,
by its OpenAlex id or its DOI (looked up). What OpenAlex cannot be asked
(another field, a title or author that excludes, years that are none) is
refused, said where the works would be: the page checks none of it
(`search/state.ts`, the tab's state, pure and tested). A query is asked
(`ask`) then resolved once (`resolve`: its journals and DOIs looked up; the
app keeps the last query's `Resolved` for its next pages and its subscription).
Sorted by relevance (without words, the most cited), the most cited or the
newest; 25 a page, *Show 25 more* from the cursor. An answer that comes after
the list it was asked for was replaced (another search, page or list: another
`results`) is dropped.

**The works found** are items of a folder of feeds of their own
(`app_data_dir/search`, `Store::Search`), so the rows, the details, the
abstracts looked up, the free PDF, the Add sheet, *in library* and *Similar in
your library* are the Feeds tab's (the item commands take the store). A new
search drops the works found before but those *saved for later* (☆, `s`:
starred in that folder, apart from the Feeds tab's Starred: works kept from a
search, not yet sure to add; `search_starred`) and those added. Each keeps the
citations OpenAlex counted (`cited`, the *Cited* column). Its works are
scored as the feeds are: the feeds' `Scoring` (`Feeds::scoring`: the
interests compiled, the title boost, the mode) is given to its folder
(`Folder::set_scoring`, as the facts of the library: to the feeds and each
copy opened; `Feeds::set_scoring`, not written), at the start on a thread of
its own and after every `feeds_set_settings`, its rows then read again
(`search-changed`). Its own `config.json` keeps no interests. The tab keeps the
search shown (its ids, total, cursor), the 20 last searches and the columns
in the window's layout (`search`); the sidebar: Results, *Saved for later
(N)*, Recent searches.

**Around a paper**: *Cited by* (`cites:`) and *References* (`citedby:`)
search again, the most cited first. **Subscribe to this search**
(`search_subscribe`) subscribes the query in the Feeds tab as a sweep of
OpenAlex (`subscription_filter`: its words in the titles and abstracts, then
its filters), fetched at once (*Subscribed to "…" in Feeds*).

**Search online**: *Online ▾* next to *Search* (hover *Search online*) is a
menu of services in the browser (the tab's own search stays OpenAlex's
alone, so as not to be slower): *Google Scholar* (*Online* itself), those
built in that take plain text (*Google*, *Semantic Scholar*, *Crossref*,
*arXiv*, *bioRxiv*, *PubMed*, *Europe PMC*, *Zenodo*: each in the menu
unless unticked in the settings, `search_services_hidden`), then the
user's (`search_services` in the settings, the Search section: a name and an
address with `{query}` or `{scholar}` in it, http or https, checked when
saved by `save_settings`), then *Add a service…* (the settings at that
section). A choice opens the browser at the service's address for the query
and the Author(s) and Year(s) fields, as one query (`search_online`, the address of crates/feeds'
`online_url`, `online.rs`, pure and tested; the page opens it). Google
Scholar's: words and "phrases" as they are, `-word`, `a:` as
`author:"Name"`, `t:` as `intitle:"…"`, `j:` as `source:"…"`, `abs:` its
words, `doi:` the DOI as a phrase, the alternatives of a field an OR, `y:`
one span of years as `as_ylo` and `as_yhi`; what it cannot be asked (a field
that excludes, `cites:`, `citedby:`, another field, two spans of years) is
refused, said in the notice. Google's and the others built in: all of it as
plain text, phrases in their quotes, `-` before what is left out, the years
as written. A user's `{query}` is those words, `{scholar}` Google Scholar's
(its years then need a `{query}` too).

The list and the details are the Feeds tab's (`ItemList`, `ItemPane`: the
columns and the buttons given by the tab; `Reader`, the item read in place of
the list, by the switch `feeds-beside`; the same keys to move, `/` with or
without ⇧), in the tab's violet (`--search`). Its actions are the table's
of both tabs (`itemActions`: *Open*, *Add…*, *Add without PDF…* and the star,
the keys `o`, `a`, `s`), in the keys, the row menu (then *Cited By*,
*References*), the selection bar and the buttons of the details, said as in
the Feeds tab but for the star, which each tab says in its words
(`StarWords`: the Feeds tab's *Star* / *Unstar*, the Search tab's *Save for
later* / *Remove from Saved for Later*, *★ Saved for later* on a button,
`SAVED_FOR_LATER` in `search/state.ts`). The interests' colours are those of the settings, in their
order, given by the window to both tabs: an interest has one colour.

## Onboarding (branch `onboarding`)

**The first start**: when the settings have no .bib once papers' default
library is looked for (`Settings::load`), the welcome window opens
(`welcome_window`, `src/routes/welcome`). *Start* says what the app does
(Library and the hotkey of the panel, Feeds, Search) and offers four ways
to a library: *Start a new library*; *Open a papers library* (a folder,
`library_open`); *Use a .bib file as it is* (added to the settings as the
Library tab adds one); *Import a .bib or RIS file into a new library* (the
file chosen, then *New*, then `library_import`; Zotero, Mendeley, EndNote…
export .bib or RIS). *Details* asks for the email and the OpenAlex key, both
optional; *Done* says what was made, the import's report and the hotkey,
and opens the library. The main window without a .bib (the status
`no-library`) says *No library yet. Set up a library*, which opens the
window at *Start*; the panel says so in its footer.

**New .bib** (File → New .bib…, the Library tab's *New .bib…*: the window
at *New*): a name (`papers` at the first start; the .bib is `<name>.bib`),
a folder, its PDFs in a folder of their own (`<folder>/files` unless chosen)
or shared with the main library (a shallow library, `papers init
--shallow`: none copied), made by `library_create` as `papers init` makes
it. The first library goes in the papers folder itself (`~/Papers` unless
set); a later one in `<papers folder>/<name>`, which follows the name until
a folder is chosen. A folder that holds a library already is refused: one
papers library a folder.

**Import** (File → Import into Library…, the Library tab's *Import…*): a
.bib, RIS or CSL-JSON file into a .bib of the library (chosen when there
are several), its PDFs copied and named by papers in a papers library;
duplicates and missing PDFs left out and counted in the report.

**The papers folder** (`papers_folder` in the settings) is the folder of the
main library: where a new .bib goes by default, later the root of sync
(`docs/sync.md`). It is papers' default library's folder when there is one,
else the first self-contained library made or opened, else chosen in the
Library tab; once set it is kept. The PDFs can be anywhere.

## Later, optional: Spotlight add-on

A small Swift helper that indexes the items of the core with Core Spotlight,
so that papers show in the Spotlight of macOS.

## Other platforms

Linux (Ubuntu, GNOME; Wayland by default, X11 available):

- The default hotkey is `Ctrl+Alt+Space`: `Alt+Space` opens the window menu
  of GNOME, KDE and Windows.
- Under Wayland an app cannot grab a global hotkey. A second launch of the
  app toggles the panel of the running app (single instance), so a custom
  desktop shortcut running `papers-desktop` stands in for the hotkey.
- The tray icon is white (`tray-light.png`) and needs AppIndicator support:
  Ubuntu has it, other GNOME desktops need an extension. The app works
  without the icon.
- Bundles: `.deb` and AppImage.

Not tested yet: on Wayland, whether the panel takes the focus when shown and
hides when it loses it. Windows is neither built nor tested (it would take
the same hotkey and the white tray icon).

## Known gaps

- The app icon is the default icon of Tauri.
- Tested on macOS only.
- The reload on a changed bibtex file is tested with a temporary file, not
  yet seen on a live library change.
