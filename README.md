# lastref-tui

Terminal UI for lastref, a read-only Btrfs snapshot space explorer.

lastref-tui shows why a Btrfs disk is full and how much space deleting a
selection of snapshots would free. It reads a scan index produced by
lastref-core, so the scanner can run as root on the machine holding the disk
while the UI runs unprivileged locally or over SSH.

## Scope

- Opening view splits used space into live files, data held by one snapshot,
  data shared between snapshots, and whatever the scan cannot explain.
- Snapshot timeline with a live total for the selected snapshots.
- Suggestions: find the fewest snapshots that free a target amount.
- Read-only. It shows the command to delete snapshots instead of running it.
- Reads lastref index v2 (and legacy v1 through lastref-core) from a local
  path or stdin (`-`).
- Linux only: glibc and musl (including Alpine), x86_64 and aarch64.
- Minimum terminal size 80×24 (smaller terminals show a clear message).

## Status

v0.3.0: Impala/diskonaut-inspired visual redesign with a centered responsive
shell, rounded colored panels and tabs, a proportional treemap for disk
usage buckets, side-by-side timeline/detail panels, centered suggestion/open
cards, live-updating suggestions, colored selection highlights, and key-hint
footers. Functionality: opening view, timeline multi-selection, read-only
delete-command modal, suggestions via the core optimizer, per-file/folder
detail drill-down over `lastref scan --detail` records, open prompt with
recent paths, help overlay, reload, stale/inconsistent warnings, and safe
terminal setup/restore. Minimum terminal 80×24.

## Build and run

```bash
cargo build --release
# binary at target/release/lastref-tui

# Open an index saved by lastref-core
./target/release/lastref-tui /var/tmp/lastref-index.jsonl

# Read an index over SSH from stdin
ssh sempre 'sudo lastref scan --mountpoint / --output -' | ./target/release/lastref-tui -

# Start with the open prompt (recent paths are offered)
./target/release/lastref-tui
```

## Keys

- Views: `1` why is the disk full, `2` timeline, `3` suggestions,
  `4` detail, `Tab`/`BackTab` cycle.
- Timeline: arrows or `h/j/k/l` move focus, `PgUp/PgDn`, `Home/End`;
  `Space`/`Enter` toggle the focused snapshot; `a` select all, `c` clear,
  `i` invert.
- `d`: read-only delete commands for the current selection (never executed).
- Suggestions: type a target (`B`, `K/KiB`, `M/MiB`, `G/GiB`, `T/TiB`, binary
  units; `KB/MB/GB/TB` are rejected as ambiguous); results update live as you
  type, `Enter` validates/runs, `y` applies to the timeline, `t` sets the
  maximum target and reruns when unreachable, `Esc` back to the timeline.
- Detail (needs an index scanned with `lastref scan --detail`): `j/k` or
  arrows move focus, `PgUp/PgDn`, `Home/End`; `Enter` opens the focused
  folder; `Backspace` or `Left` goes up a directory; `[`/`]` cycles roots;
  `/` or `f` edits the path filter (`Enter` keeps, `Esc` clears); `s` cycles
  sorting (size, exclusive, shared, path). Without detail records the view
  shows how to rescan and remains usable.
- `o` open another index, `r` reload the current file, `?` help,
  `q` or `Ctrl-C` quit.
- Open prompt: `Enter` load the typed path (or the selected recent when the
  path is empty), `Tab`/`Up`/`Down` select recent paths, `Backspace` edit,
  `Esc` back/quit.

## Roadmap

- **v0.1.0** — opening view, timeline multi-selection with live freed total,
  read-only delete-command modal, suggestions via the core optimizer.
- **v0.2.0** — per-file/folder detail view over core v0.5 `FileDetail`
  records (folder drill-down, sorting, path filter, missing-detail guidance).
- **v0.2.1** — polish: strict 80×24 minimum, Unicode display width and
  control-character sanitization, detail root follow/filter fixes, clearer
  status/help, and no-TTY error handling.
- **v0.2.2** — open prompt selectable recents/empty-Enter load, canonical
  recent paths, clearer prompt instructions/footer.
- **v0.3.0** (this release) — Impala/diskonaut-style responsive UI redesign:
  centered shell, colored rounded panels/tabs, treemap opening view,
  side-by-side timeline/detail panels, centered cards, live suggestions,
  highlighted rows and key-hint footers.
- **Later (candidates)** — timeline filter/search, snapshot comparison,
  OSC52 copy, saved selections.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in
[docs/decisions.md](docs/decisions.md) and validation notes in
[docs/proof.md](docs/proof.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
