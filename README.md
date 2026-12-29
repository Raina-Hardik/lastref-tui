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
- Read-only. It shows the command to delete snapshots instead of running it.
- Reads lastref index v2 (and legacy v1 through lastref-core) from a local
  path or stdin (`-`).
- Linux only: glibc and musl (including Alpine), x86_64 and aarch64.

## Status

v0.1.0 is in development. T0 is implemented: index loading from a path or
stdin, an open prompt with recent paths under XDG state, header metadata with
stale badge, help overlay, reload, and terminal setup/restore with a panic
hook. The opening view, timeline selection, delete-command modal, and
suggestions land in T1–T3.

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

Keys (T0):

- `o` open another index, `r` reload the current file, `?` help,
  `q` or `Ctrl-C` quit.
- In the open prompt: `Enter` load, `Tab` cycle recent paths, `Backspace`
  edit, `Esc` cancel.

## Roadmap

- **v0.1.0** — opening view, timeline multi-selection with live freed total,
  read-only delete-command modal, suggestions via the core optimizer.
- **v0.2.0** — per-file/folder detail view over core v0.5 `FileDetail`
  records, plus real-index polish.
- **Later (candidates)** — timeline filter/search, snapshot comparison,
  OSC52 copy, saved selections.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in
[docs/decisions.md](docs/decisions.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
