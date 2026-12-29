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
- **Minimum terminal:** 60×16; smaller terminals show a "terminal too small"
  message instead of rendering a broken frame.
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
  and the command modal fit inside the 60×16 minimum terminal.
- **Notices:** reload/open errors and informational messages use one row
  between the header and body, keeping the status line for live selection
  math.
