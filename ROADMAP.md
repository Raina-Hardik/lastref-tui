# Roadmap

## Released

- **v0.1.0** — opening view, timeline multi-selection with live freed total,
  read-only delete-command modal, suggestions via the core optimizer.
- **v0.2.0** — per-file/folder detail view over core v0.5 `FileDetail`
  records (folder drill-down, sorting, missing-detail guidance).
- **v0.2.1** — polish: strict 80×24 minimum, Unicode display width and
  control-character sanitization, detail root follow fixes, clearer
  status/help, and no-TTY error handling.
- **v0.2.2** — open prompt selectable recents/empty-Enter load, canonical
  recent paths, clearer prompt instructions/footer.
- **v0.3.0** — Impala/diskonaut-style responsive UI redesign: colored rounded
  panels/tabs, treemap opening view, side-by-side timeline/detail panels,
  centered cards, live suggestions, highlighted rows and key-hint footers.
- **v0.4.0** — super-simple spacious UI: full-width dashboard with inner
  padding and centered footer/status, interactive treemap walkthrough
  (arrows/Enter/Backspace to read bucket and entry details), full-panel Free
  space form with live results, filter input removed from Detail, centered
  padded popups.
- **v0.4.1** — Screen 3 renamed and rewritten as “Free space” in plain
  language: “How much space do you want to free?”, example units, “Delete
  these N snapshots to free X”, and explicit next step (`y` selects them on
  the Timeline, then `d` shows the delete command).
- **v0.4.2** — accepts common `KB/MB/GB/TB` spellings as binary units
  alongside `KiB/MiB/GiB/TiB` and short `K/M/G/T`; only unknown unit suffixes
  are rejected.
- **v0.4.3** — README screenshots for all four views plus bucket walkthrough,
  clearer bucket entry names (`snap N`), and wrapped/fit Free space apply
  hint.
- **v0.4.4** — published to crates.io; depends on `lastref-core` from
  crates.io and publishes via CI on tags/manual dispatch.

## Next (candidates)

- Timeline search/filter.
- Snapshot comparison/diff.
- OSC52 copy for delete-command modal text.
- Saved selections.
- Optional theme picker/config (e.g. `ratatui-themes`; keep `NO_COLOR`).
- Directory-level treemap drill-down from `--detail` records.
