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
- Target snapshot layouts: Snapper first, then Timeshift.
- Read-only. It shows the command to delete snapshots instead of running it.
- Linux only: glibc and musl (including Alpine), x86_64 and aarch64.

## Status

Early design stage.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
