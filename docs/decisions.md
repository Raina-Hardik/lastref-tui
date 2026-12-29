# Decisions

## 2026-12-29 — T0 bootstrap

- **Toolkit:** Ratatui 0.30 with the crossterm 0.29 backend, clap derive for
  the CLI, and a single-threaded blocking event loop. No async runtime.
- **Core dependency:** `lastref-core` pinned to git tag `v0.5.0`; bump the tag
  deliberately when adopting a newer core release. Local joint development may
  use an untracked Cargo path override.
- **CLI:** `lastref-tui [INDEX]`. `INDEX` is a path, or `-` for stdin; omitted
  starts the open prompt. `--help` and `--version` exit without touching the
  terminal.
- **Initial load errors:** print to stderr and exit non-zero before entering
  the alternate screen, so CLI behavior is testable and non-TTY safe. Errors
  from in-app open/reload are rendered inside the TUI and keep the previous
  index loaded.
- **Recents:** plain-text file `$XDG_STATE_HOME/lastref/recent-indexes`, one
  path per line, newest first, max 10, written only after successful path
  loads. Recents are disabled silently if XDG resolution fails. No index
  content is copied.
- **Terminal safety:** `ratatui::try_init()` installs a panic hook that
  restores the terminal and returns an error cleanly if the terminal cannot be
  initialized; an RAII guard also calls `ratatui::restore()` on normal return
  and errors. Ctrl-C is handled as a key event through the normal quit path.
- **Minimum terminal:** originally 60×16 in T0, tightened to **80×24** during
  polish so the header metadata, footers, opening view warnings, timeline
  detail pane, and modal all fit without clipping. Smaller terminals show a
  "terminal too small" message instead of rendering a broken frame.
- **Byte units (for T1+):** binary units everywhere (`1 KiB = 1024 B`);
  formatter emits `B/KiB/MiB/GiB/TiB`; target parser accepts `B`, `KiB/K`,
  `MiB/M`, `GiB/G`, `TiB/T` and rejects ambiguous `KB/MB/GB/TB`.
- **Timeline layout (T1):** vertical scrolling list, one row per logical
  snapshot, with a focused-snapshot detail pane below; no horizontal card
  strip in v0.1.0.
- **Delete commands (T1):** read-only command text only; never executed.
  Snapper uses `sudo snapper -c <config> delete <display_name>`; Timeshift
  uses `sudo timeshift --delete --snapshot <display_name>` with a warning, plus
  a universal `sudo btrfs subvolume delete <path>` fallback section. Command
  strings are verified and locked by tests in T1.
- **Clipboard:** none in v0.1.0; command modal text is selectable in the
  terminal. OSC52 is a later option.

## 2026-12-29 — T1–T3 views and behavior

- **Opening buckets:** groups with any live-root owner count as live data
  (including mixed live + snapshot groups); all-snapshot groups with one owner
  are one-snapshot data; two or more owners are shared-snapshot data;
  unexplained comes from totals. The view shows `bucket_sum == data_used` and
  surfaces a warning when inconsistent (stale indexes).
- **Logical snapshots:** Snapper entries are one item each. Timeshift entries
  group by `(config, display_name, timestamp)` so consistent multi-root
  snapshots collapse and inconsistent timestamps stay separate. Items sort by
  parsed RFC 3339 timestamp ascending (nanoseconds included, offsets
  normalized), then fallback display name/key for entries without a timestamp.
- **Selection:** state is a `BTreeSet<u64>` of snapshot root ids. Toggling a
  logical snapshot selects/clears all its roots; partial root sets show `[~]`
  and are completed on toggle. `a` selects all, `c` clears, `i` inverts
  root-level membership. Freed/remaining bytes always call core
  `Index::freed_bytes` / `freed_metadata_bytes`.
- **Suggestions keys:** the target input is a text-input mode, so digits,
  `q`, `?`, etc. type characters instead of switching views/quitting; `Esc`
  returns to the timeline, `Tab`/`BackTab` switch views, `Enter` runs, `y`
  applies a success selection, and `t` fills the maximum when the outcome is
  unreachable. Ctrl-C still quits everywhere.
- **Partial Timeshift selections:** `timeshift --delete --snapshot <name>`
  deletes all roots of a logical snapshot, so it is only suggested when all
  roots are selected. Partial selections are listed with a warning and
  covered by the manager-independent subvolume command section.
- **Layout:** responsive single-line header uses full UUID/timestamp when it
  fits (it fits exactly at 80 columns with a stale badge) and a compact
  shortened UUID/date below that; footers are sized to fit 80 columns; help
  and the command modal fit inside the minimum terminal (80×24 since the
  v0.2.1 polish pass).
- **Notices:** reload/open errors and informational messages use one row
  between the header and body, keeping the status line for live selection
  math.

## 2026-12-29 — v0.2.0 detail view (T4)

- **Data source:** detail view is descriptive and uses only core v0.5
  `Index::files` (`FileDetail`) records from indexes scanned with `--detail`.
  Freed-space math remains exclusively `Index::freed_bytes` /
  `freed_metadata_bytes` over extent groups. Without detail records the view
  shows a rescan hint and other views remain usable.
- **Aggregation:** for the selected root and directory, immediate child
  folders aggregate all files in their subtree (bytes/exclusive/shared summed
  with saturation, file count recorded); immediate child files use the core
  record directly. Because shared extents are recorded per referencing
  file/root and hardlinks are separate file records, folder sums are
  descriptive and can exceed extent-group totals; this is documented in the
  focused-entry pane and help.
- **Root selection:** entering detail prefers the focused timeline
  snapshot's first root with detail records, then a live root with records,
  then any root with records; `[`/`]` cycles roots and resets directory/filter.
- **Navigation:** vertical list with `j/k`/arrows, `PgUp/PgDn`, `Home/End`;
  `Enter` enters a folder; `Backspace`/`Left` goes to parent; `/` or `f`
  enters filter editing (text-input mode captures digits/q; `Enter` keeps the
  filter, `Esc` clears it); `s` cycles sort modes size → exclusive → shared →
  path. Filter is a case-insensitive substring match on entry paths at the
  current directory level.
- **Performance:** entries are cached in `DetailState` and recomputed only
  when root/directory/filter/sort changes (or on reload), not every frame.
  Rendering only walks the visible window.
- **Reload:** same-filesystem reload keeps the selected root/directory/filter/
  sort when still valid; stale roots fall back to automatic selection.

## 2026-12-29 — Perfection pass (v0.2.1)

- **Minimum terminal raised to 80×24** so all standard screens fit without
  clipping; a smaller terminal gets the too-small message. The full header is
  used when it fits (exactly 80 columns with a stale badge at 80×24) and a
  compact header with a width-clipped mountpoint below that.
- **Detail root sync:** entering Detail from Timeline now follows the focused
  timeline snapshot's root (if it has detail records), unless the selected root
  already belongs to that snapshot. Entering from other views keeps the chosen
  root. Going up a directory clears the filter along with entering a folder.
- **Unicode and terminal safety:** column padding/truncation is display-width
  aware (CJK/wide characters), timestamps are sliced by chars and validated
  with the ASCII check + real calendar dates, and all untrusted index strings
  (names, descriptions, paths, commands, notices) have control characters
  sanitized before rendering so crafted indexes cannot inject escape sequences
  or line breaks. Command modal warnings/keys stay fixed while commands scroll.
- **Suggestions:** `t` on an unreachable result fills the maximum target and
  immediately reruns the optimizer.
- **No-TTY behavior:** starting without an index and without a terminal exits
  non-zero with a clear "cannot initialize terminal (is this a TTY?)" error
  instead of a raw OS error.

## 2026-12-29 — Open prompt usability (v0.2.2)

- **Selectable recents:** the first recent path is highlighted; `Tab`, `Down`,
  and `Up` cycle recent paths and fill the path field. Pressing `Enter` with an
  empty path loads the selected recent (or the first recent), so a bare
  `lastref-tui` launch with existing recents is immediately usable.
- **Canonical recents:** successful path loads store canonical absolute paths
  and existing relative entries are canonicalized when loaded, so recents keep
  working from another working directory.
- **Clearer prompt:** the opening screen states it opens a JSONL index, marks
  the selected recent and highlighted input, and the footer says `Esc quit`
  when no index is loaded vs `Esc back` when opened over a loaded index.
- **First-run diagnosis:** a bare `cargo run` shows this open prompt; it is not
  the main timeline yet. Load an index with
  `cargo run -- tests/fixtures/snapper-v2.jsonl` or Enter on the recent path.

## 2026-12-29 — Impala/diskonaut-style UI redesign (v0.3.0)

- **Centered responsive shell:** loaded views render inside a dashboard area
  capped at 132×60 and centered horizontally/vertically, so large terminals no
  longer show a tiny block anchored at the top-left. Header tabs and metadata
  collapse from one row to two when needed; footers use key chips that drop
  trailing lower-priority hints when narrow.
- **Theme:** rounded panels and active tabs, cyan accents, green success,
  yellow warnings, red errors, muted metadata, selected/focused rows with a
  cyan background (reverse fallback), and `NO_COLOR` support that keeps
  symbols/labels meaningful without color.
- **Opening view:** proportional slice-and-dice treemap of the four buckets
  (colored blocks with labels/amounts) beside a summary panel with headline
  totals, legend rows, metadata/system stats, and stale/inconsistency warnings.
- **Timeline & detail:** side-by-side responsive list + focused card views
  instead of a detail pane pinned to the bottom of tall terminals. Focused
  rows are highlighted; marker colors show unchecked/selected/partial state;
  detail list supports compact versus wide column layouts.
- **Suggestions:** centered card sized to its content; live optimizer preview
  updates as the target becomes valid while typing (incomplete input stays
  quiet until Enter reports the parse error); result counts and exact or
  approximate badges are color-coded.
- **Open prompt, help, delete modal:** all centered rounded popups over the
  current screen. The open prompt uses a highlighted input line and selectable
  recent rows; help is sectioned; the delete modal uses warn title/footer,
  command `$` prompts, colored section headings, and fixed key hints.
- **Reactive behavior:** layouts reflow on resize, suggestions update live,
  detail sorts recompute immediately, and selection/status math updates via
  core `Index::freed_bytes`.

## 2026-12-29 — super-simple spacious UI + treemap walkthrough (v0.4.0)

- **Spacious layout:** removed the fixed 132×60 shell cap that squeezed
  content into a narrow column on wide terminals. The dashboard now fills the
  terminal with a small margin (2 cols / 1 row when space allows) and adds one
  column of inner padding to panels. Status and key-hint footer lines are
  centered so the bottom bar aligns visually with centered content.
- **Interactive opening walkthrough:** the treemap tiles are focusable. Arrows
  or `hjkl` move the double-border highlight between Live / One / Shared /
  Unexplained. `Enter` opens the bucket as a simple list of owner-group or
  snapshot entries with byte sizes; `Enter` again opens a readable detail card
  with owner paths and explanation; `Backspace`/`Esc` walks back out. Bucket
  entries are computed by `model_view::bucket_entries` from core extent groups
  (no invented math).
- **Suggestions:** now a full-body panel instead of a small floating card;
  the form/status content is centered in the panel, the input line is a full
  highlighted bar, and results still update live while typing.
- **Detail simplification:** removed the `/` filter-input mode entirely so
  there is no awkward inline text editing during browsing; navigation is just
  arrows/Enter/Backspace, `[`/`]` roots, and `s` sort. Meta line is one simple
  breadcrumb/sort line.
- **Help/modal/prompt:** padded popup content, help includes the Why
  walkthrough and no longer mentions filter mode.

## 2026-12-29 — Screen 3 clarity: “Free space” (v0.4.1)

- The third screen answers one question: “how much space do you want to
  free?” It is renamed from `Suggest` to `Free space`, uses plain-language
  copy and examples (500 MiB / 10 GiB / 2 TiB), and states the maximum
  possible saving up front.
- Results show the user-facing action first (“Delete these N snapshots to
  free at least your target:”), the snapshot list, the actual freed bytes and
  exact/approximate badge, then the next step: `y` selects those snapshots on
  the Timeline (where `d` shows the read-only delete command). Internal
  “root(s)” counting is no longer shown unless a Timeshift snapshot is
  partially selected.
- This is the core optimizer in the UI: it chooses the fewest snapshots whose
  deletion frees at least the requested target using shared-extent accounting.

## 2026-12-30 — crates.io publishing (v0.4.4)

- `lastref-core` v0.5.0 is published on crates.io; `lastref-tui` now depends
  on `lastref-core = "0.5.0"` from the registry instead of the git tag.
- `.github/workflows/release.yml` validates that the tag (or manual-dispatch
  input version) matches `Cargo.toml`, runs CI, creates the GitHub release on
  tags, and runs `cargo publish --locked` using the `CARGO_REGISTRY_TOKEN`
  repository secret. `workflow_dispatch` exists for re-publishing a version
  whose tag already exists (used for core v0.5.0).
- Version bumped to 0.4.4 and published via tag `v0.4.4`.

## 2026-12-29 — Screenshots and bucket label polish (v0.4.3)

- Added README screenshots generated deterministically from the actual TUI
  render buffer (TestBackend buffer → styled SVG → PNG with JetBrains Mono
  Nerd Font) against a realistic demo index, covering Why/treemap, a bucket
  walkthrough, Timeline selection, Free space, and Detail.
- Bucket entries now prefix snapshot names (`snap 1`, `snap 2 + snap 3`)
  alongside `live /` so lists are readable at a glance rather than looking
  like arithmetic.

## 2026-12-29 — Lenient KB/MB/GB/TB units (v0.4.2)

- Users type `3kb` far more naturally than `3kib`. All suffixes `K/KB/KiB`,
  `M/MB/MiB`, `G/GB/GiB`, `T/TB/TiB` are now accepted case-insensitively and
  treated as binary (1 KB = 1 KiB = 1024 B). The example placeholder uses
  `500 MB / 10 GB / 2 TB` and help documents that they are binary. Only truly
  unknown suffixes are rejected.
