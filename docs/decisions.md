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
