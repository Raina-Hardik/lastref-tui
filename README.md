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

## Status

v0.1.0: opening view, timeline multi-selection, read-only delete-command
modal, suggestions via the core optimizer, open prompt with recent paths,
help overlay, reload, stale/inconsistent warnings, and safe terminal
setup/restore.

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
  `Tab`/`BackTab` cycle.
- Timeline: arrows or `h/j/k/l` move focus, `PgUp/PgDn`, `Home/End`;
  `Space`/`Enter` toggle the focused snapshot; `a` select all, `c` clear,
  `i` invert.
- `d`: read-only delete commands for the current selection (never executed).
- Suggestions: type a target (`B`, `K/KiB`, `M/MiB`, `G/GiB`, `T/TiB`, binary
  units; `KB/MB/GB/TB` are rejected as ambiguous), `Enter` run, `y` apply to
  the timeline, `t` set the target to the maximum when unreachable, `Esc`
  back to the timeline.
- `o` open another index, `r` reload the current file, `?` help,
  `q` or `Ctrl-C` quit.
- Open prompt: `Enter` load, `Tab` cycle recent paths, `Backspace` edit,
  `Esc` cancel.

## Roadmap

- **v0.1.0** (this release) — opening view, timeline multi-selection with live
  freed total, read-only delete-command modal, suggestions via the core
  optimizer.
- **v0.2.0** — per-file/folder detail view over core v0.5 `FileDetail`
  records, plus real-index polish.
- **Later (candidates)** — timeline filter/search, snapshot comparison,
  OSC52 copy, saved selections.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in
[docs/decisions.md](docs/decisions.md) and validation notes in
[docs/proof.md](docs/proof.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
