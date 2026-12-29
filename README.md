# lastref-tui

Terminal UI for lastref, a read-only Btrfs snapshot space explorer.

lastref-tui shows why a Btrfs disk is full and how much space deleting a
selection of snapshots would free. It reads a scan index produced by
lastref-core, so the scanner can run as root on the machine holding the disk
while the UI runs unprivileged locally or over SSH.

## Screenshots

![Why is this disk full?](docs/screenshots/why.png)

| Timeline | Walk into a bucket |
| --- | --- |
| ![Timeline with selected snapshots](docs/screenshots/timeline.png) | ![Shared snapshots bucket](docs/screenshots/bucket.png) |

| Free space | Detail |
| --- | --- |
| ![Free space target and suggestion](docs/screenshots/free-space.png) | ![File and folder detail](docs/screenshots/detail.png) |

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

## Install

```bash
cargo install lastref-tui
```

## Status

v0.4.4: published on crates.io; depends on `lastref-core = "0.5.0"` from
crates.io and publishes from CI on release tags. v0.4.3 added README
screenshots, clearer bucket entry labels (`snap 1`, `live /`), and a shorter
Free space apply hint that fits on one line. v0.4.2 added
lenient size units — `3kb`, `3KB`, `3KiB`, `3k` all work and mean binary KiB
(1 KB = 1 KiB = 1024 B); examples use common `MB/GB/TB` spelling. v0.4.1
clarified the “Free space” screen — renamed tab and plain-language flow for
choosing a target size and seeing the fewest snapshots to delete. v0.4.0
brought the simpler, spacious UI: full-width dashboard with small margins and
inner padding, centered status/key-hint footer, interactive disk-usage
treemap you can walk with arrows and open with Enter to read bucket and entry
details (Backspace/Esc back), clean side-by-side timeline/detail panels,
full-panel Free space form with live results, centered open/help/modal
popups, and no filter-input mode in Detail. Functionality: timeline
multi-selection, read-only delete-command modal, core optimizer suggestions,
per-file/folder detail over `lastref scan --detail` records, open prompt with
recent paths, help overlay, reload, stale/inconsistent warnings, and safe
terminal setup/restore. Minimum terminal 80×24.

## Build and run

```bash
cargo install lastref-tui     # from crates.io
# or build locally:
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

- Views: `1` why is the disk full, `2` timeline, `3` free space (choose a
  target size and see the fewest snapshots to delete), `4` detail,
  `Tab`/`BackTab` cycle.
- Why: arrows/`hjkl` move between the colored disk-usage tiles, `Enter`
  opens the bucket, `Enter` again reads an entry's details, `Backspace`/`Esc`
  steps back out to the treemap.
- Timeline: arrows or `h/j/k/l` move focus, `PgUp/PgDn`, `Home/End`;
  `Space`/`Enter` toggle the focused snapshot; `a` select all, `c` clear,
  `i` invert.
- `d`: read-only delete commands for the current selection (never executed).
- Free space: answer “how much space do you want to free?” (`B`,
  `K/KB/KiB`, `M/MB/MiB`, `G/GB/GiB`, `T/TB/TiB` — all binary, so
  1 KB = 1 KiB = 1024 B, 1 GB = 1024 MB). It shows the fewest snapshots to
  delete and how much that frees; results update live as you type, `Enter`
  validates/runs, `y` selects those snapshots on the Timeline (then `d` shows
  the delete command), `t` retries with the maximum freeable size when
  unreachable, `Esc` back to the Timeline.
- Detail (needs an index scanned with `lastref scan --detail`): `j/k` or
  arrows move focus, `PgUp/PgDn`, `Home/End`; `Enter` opens the focused
  folder; `Backspace` or `Left` goes up a directory; `[`/`]` cycles roots;
  `s` cycles sorting (size, exclusive, shared, path). Without detail records
  the view shows how to rescan and remains usable.
- `o` open another index, `r` reload the current file, `?` help,
  `q` or `Ctrl-C` quit.
- Open prompt: `Enter` load the typed path (or the selected recent when the
  path is empty), `Tab`/`Up`/`Down` select recent paths, `Backspace` edit,
  `Esc` back/quit.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [ROADMAP.md](ROADMAP.md).
Decisions are recorded in [docs/decisions.md](docs/decisions.md) and
validation notes in [docs/proof.md](docs/proof.md).

## License

Licensed under either of [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
