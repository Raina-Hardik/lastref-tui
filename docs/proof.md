# Proof notes

Validation performed on the v0.1.0–v0.2.1 TUI in addition to the automated
test suite (`mise run check`).

## Automated checks

- Unit tests cover format/parse helpers, opening buckets, logical snapshot
  grouping/sorting, selection operations, delete commands, suggestions state,
  detail aggregation/sorting/filtering/hardlinks, Unicode width/sanitization,
  and `TestBackend` rendering of every view/modal/empty/error/stale state at
  80×24 (minimum), 120×40, and smaller sizes showing the too-small message.
- CLI integration tests cover `--help`, `--version`, missing/malformed paths,
  malformed `-` stdin input, and starting with no index on a non-TTY without
  entering the alternate screen.
- Fixtures: Snapper v2 (`tests/fixtures/snapper-v2.jsonl`, with file detail)
  and legacy v1 (`snapper-v1.jsonl`) loaded through `lastref-core`.

## Fixture expectations

On `snapper-v2.jsonl`:

- Opening buckets: live `6144 B`, one-snapshot `2048 B`, shared-snapshot
  `4096 B`, unexplained `4096 B`; sum `16384 B` equals `data_used_bytes`.
  Metadata used `8192 B`, system used `64 B`.
- Selecting snapshot 1 (root `257`) frees `2048 B` data + `1024 B` metadata;
  data used goes `16.0 KiB → 14.0 KiB`. The shared group owned by `{257, 258}`
  is not freed until both snapshots are selected.
- Delete commands for both snapshots:
  - `sudo snapper -c root delete 1`
  - `sudo snapper -c root delete 2`
  - `sudo btrfs subvolume delete /.snapshots/1/snapshot`
  - `sudo btrfs subvolume delete /.snapshots/2/snapshot`

## PTY smoke test (manual)

Ran the debug binary in an 80×24 pseudo-terminal with the Snapper fixture and
verified terminal output/exit behavior:

- Timeline view, selection status, delete-command modal, suggestions view,
  running a `2048 B` target, applying with `y`, and help overlay all render
  and transition.
- `q`, `Ctrl-C`, and `Esc` on the open prompt exit 0 and emit the terminal
  restore sequence (`leave alternate screen`/show cursor).
- 13/13 smoke checks passed. A follow-up SMOKE run exercised detail-view key
  handling (enter view, cycle root, folder enter/up, filter edit, sort cycle,
  quit) and exited 0 with terminal restore. A further polish run verified the
  suggestions max shortcut rerun, read-only modal, Unicode/control-character
  rendering, and resizing a 79×23 terminal to 80×24 (too-small message →
  rendered UI, clean exit and restore).
- `mise run check` green (140 unit + 6 CLI tests at v0.4.1). Layout tests
  cover minimum 80×24, full-width spacious shell (150×45), treemap
  geometry/non-overlap and focus, bucket drill-down/read/back navigation,
  live suggestion preview, control-character sanitization, and Unicode width
  handling.
- Bare launch smoke test (PTY): open prompt → empty Enter loads the selected
  recent index → `2` switches to timeline; verified after canonical recents.

## Detail view expectations (`snapper-v2.jsonl`)

The fixture includes `--detail`-style file records:

- root 256 (live `/`): `/file.bin` 8192 B (4096 exclusive + 4096 shared),
  `/dir/other.bin` 2048 B exclusive → 2 files, 10240 B total.
- root 257 (`1 [snapper/root]`): `/file.bin` 8192 B (all shared).
- root 258 (`2 [snapper/root]`): `/snap-only.txt` 1024 B exclusive.
- Entering detail from the timeline with focus on snapshot 1 selects root 257;
  `[`/`]` cycles roots; selecting root 256 shows `/file.bin` and folder `/dir`
  (2048 B, 1 file) sorted by size, with path sort putting `/dir` first.

## Performance sanity

- Timeline/status: synthetic index with 150 snapshots and 500 owner groups,
  120×40 terminal, debug build: a full `TestBackend` render plus selection
  freed-space computation took about **6.8 ms**.
- Detail: 4000 files across 50 top-level folders, debug build: initial
  aggregation took about **1.6 ms** and a 120×40 render about **4.4 ms**;
  entries are cached and recomputed only on root/dir/filter/sort changes.
- The event loop only redraws after input events, not on a timer.

## Known limits (v0.2.1)

- Timeshift commands are shown only for fully selected logical snapshots;
  partial selections show a warning and rely on the manual subvolume fallback
  so the suggested command matches the selected roots.
- Approximate optimizer results are rendered distinctly; with the default
  search budget, normal home-sized indexes finish exactly.
- Detail view aggregates per-file records descriptively; shared extents and
  hardlinks are counted per referencing file/path, so per-folder sums are not
  a freed-space prediction.
