# Proof notes

Validation performed on the v0.1.0 TUI in addition to the automated test
suite (`mise run check`).

## Automated checks

- Unit tests cover format/parse helpers, opening buckets, logical snapshot
  grouping/sorting, selection operations, delete commands, suggestions state,
  and `TestBackend` rendering of every view/modal/empty/error/stale state at
  80×24, 120×40, 60×16 (minimum), and 40×10 (too-small message).
- CLI integration tests cover `--help`, `--version`, missing/malformed paths,
  and malformed `-` stdin input without entering the alternate screen.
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
- 13/13 smoke checks passed; `mise run check` green.

## Performance sanity

Synthetic index with 150 snapshots and 500 owner groups, 120×40 terminal, debug
build: a full `TestBackend` render plus selection freed-space computation took
about **6.8 ms**. The event loop only redraws after input events, not on a
timer.

## Known limits (v0.1.0)

- Timeshift commands are shown only for fully selected logical snapshots;
  partial selections show a warning and rely on the manual subvolume fallback
  so the suggested command matches the selected roots.
- Approximate optimizer results are rendered distinctly; with the default
  search budget, normal home-sized indexes finish exactly.
- Per-file/folder detail view is deferred to v0.2.0 (`FileDetail` records from
  `lastref scan --detail`).
