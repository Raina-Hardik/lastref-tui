//! Pure view-model logic derived from a `lastref-core` [`Index`].
//!
//! Everything here is independent of terminal rendering so it can be tested
//! exhaustively.

use std::collections::{BTreeMap, BTreeSet};

use lastref_core::Index;

/// Opening-view buckets derived from index groups and totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpeningBuckets {
    /// Data in groups with at least one live-root owner.
    pub live_bytes: u64,
    /// Data in groups whose only owner is one snapshot root.
    pub one_snapshot_bytes: u64,
    /// Data in groups whose owners are two or more snapshot roots.
    pub shared_snapshot_bytes: u64,
    /// Data bytes the scan could not account for.
    pub unexplained_data_bytes: u64,
    /// Metadata bytes reported used by the filesystem.
    pub metadata_used_bytes: u64,
    /// System bytes reported used by the filesystem.
    pub system_used_bytes: u64,
    /// Total data bytes reported used by the filesystem.
    pub data_used_bytes: u64,
    /// Total data bytes accounted for in groups.
    pub accounted_data_bytes: u64,
    /// Sum of the four data buckets.
    pub bucket_sum: u64,
    /// True when the four buckets sum exactly to `data_used_bytes`.
    pub consistent: bool,
}

impl OpeningBuckets {
    /// Sum of the four data buckets (saturating).
    pub fn total_buckets(&self) -> u64 {
        self.bucket_sum
    }
}

/// Compute the opening-view buckets from an index.
pub fn opening_buckets(index: &Index) -> OpeningBuckets {
    let live_roots: BTreeSet<u64> = index.live_roots.iter().map(|root| root.root_id).collect();
    let snapshot_roots = index.snapshot_root_ids();

    let mut live_bytes = 0u64;
    let mut one_snapshot_bytes = 0u64;
    let mut shared_snapshot_bytes = 0u64;

    for group in &index.groups {
        if group.owners.is_empty() {
            continue;
        }
        if group.owners.iter().any(|owner| live_roots.contains(owner)) {
            live_bytes = live_bytes.saturating_add(group.bytes);
        } else if group
            .owners
            .iter()
            .all(|owner| snapshot_roots.contains(owner))
        {
            if group.owners.len() == 1 {
                one_snapshot_bytes = one_snapshot_bytes.saturating_add(group.bytes);
            } else {
                shared_snapshot_bytes = shared_snapshot_bytes.saturating_add(group.bytes);
            }
        }
    }

    let unexplained_data_bytes = index.totals.unexplained_data_bytes;
    let bucket_sum = live_bytes
        .saturating_add(one_snapshot_bytes)
        .saturating_add(shared_snapshot_bytes)
        .saturating_add(unexplained_data_bytes);

    OpeningBuckets {
        live_bytes,
        one_snapshot_bytes,
        shared_snapshot_bytes,
        unexplained_data_bytes,
        metadata_used_bytes: index.totals.metadata_used_bytes,
        system_used_bytes: index.totals.system_used_bytes,
        data_used_bytes: index.totals.data_used_bytes,
        accounted_data_bytes: index.totals.accounted_data_bytes,
        bucket_sum,
        consistent: bucket_sum == index.totals.data_used_bytes,
    }
}

/// Opening-view buckets for interactive drill-down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucketKind {
    /// Data shared with or held by live roots.
    Live,
    /// Data exclusive to one snapshot.
    OneSnapshot,
    /// Data shared between two or more snapshots.
    Shared,
    /// Data the scan could not attribute.
    Unexplained,
}

impl BucketKind {
    /// Buckets in display/navigation order.
    pub const ALL: [BucketKind; 4] = [
        BucketKind::Live,
        BucketKind::OneSnapshot,
        BucketKind::Shared,
        BucketKind::Unexplained,
    ];

    /// Full display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Live => "Live data",
            Self::OneSnapshot => "One snapshot",
            Self::Shared => "Shared snapshots",
            Self::Unexplained => "Unexplained",
        }
    }

    /// Short treemap label.
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Live => "Live",
            Self::OneSnapshot => "One",
            Self::Shared => "Shared",
            Self::Unexplained => "Unexpl.",
        }
    }
}

/// One readable entry inside an opening-view bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketEntry {
    /// Short headline for the entry row.
    pub title: String,
    /// Bytes attributed to this entry.
    pub bytes: u64,
    /// Read-screen detail lines.
    pub details: Vec<String>,
}

struct OwnerInfo {
    short: String,
    detail: String,
}

fn owner_info(index: &Index) -> BTreeMap<u64, OwnerInfo> {
    let mut info = BTreeMap::new();
    for item in logical_snapshots(index) {
        for root in &item.roots {
            info.insert(
                root.root_id,
                OwnerInfo {
                    short: format!("snap {}", item.display_name),
                    detail: format!(
                        "snapshot {} [{}] · root {} · {}",
                        item.display_name,
                        item.manager_label(),
                        root.root_id,
                        root.path
                    ),
                },
            );
        }
    }
    for live in &index.live_roots {
        info.insert(
            live.root_id,
            OwnerInfo {
                short: format!("live {}", live.path),
                detail: format!("live root {} · {}", live.root_id, live.path),
            },
        );
    }
    info
}

fn owner_short(info: &BTreeMap<u64, OwnerInfo>, root_id: u64) -> String {
    info.get(&root_id)
        .map(|owner| owner.short.clone())
        .unwrap_or_else(|| format!("root {root_id}"))
}

fn owner_detail(info: &BTreeMap<u64, OwnerInfo>, root_id: u64) -> String {
    info.get(&root_id)
        .map(|owner| owner.detail.clone())
        .unwrap_or_else(|| format!("root {root_id}"))
}

/// Build the readable breakdown entries for one opening-view bucket.
pub fn bucket_entries(index: &Index, kind: BucketKind) -> Vec<BucketEntry> {
    let info = owner_info(index);
    let snapshot_roots = index.snapshot_root_ids();
    let live_roots: BTreeSet<u64> = index.live_roots.iter().map(|root| root.root_id).collect();
    let mut entries = Vec::new();

    match kind {
        BucketKind::Live => {
            for group in &index.groups {
                if !group.owners.iter().any(|owner| live_roots.contains(owner)) {
                    continue;
                }
                let title = group
                    .owners
                    .iter()
                    .map(|root| owner_short(&info, *root))
                    .collect::<Vec<_>>()
                    .join(" + ");
                let mut details: Vec<String> = group
                    .owners
                    .iter()
                    .map(|root| owner_detail(&info, *root))
                    .collect();
                details.push(format!(
                    "{} held in this owner group; live data is never freed by deleting snapshots.",
                    crate::format::format_bytes(group.bytes)
                ));
                entries.push(BucketEntry {
                    title,
                    bytes: group.bytes,
                    details,
                });
            }
        }
        BucketKind::OneSnapshot => {
            for group in &index.groups {
                if group.owners.len() != 1 {
                    continue;
                }
                let owner = group.owners[0];
                if !snapshot_roots.contains(&owner) {
                    continue;
                }
                entries.push(BucketEntry {
                    title: owner_short(&info, owner),
                    bytes: group.bytes,
                    details: vec![
                        owner_detail(&info, owner),
                        format!(
                            "{} of data is owned only by this snapshot.",
                            crate::format::format_bytes(group.bytes)
                        ),
                    ],
                });
            }
        }
        BucketKind::Shared => {
            for group in &index.groups {
                if group.owners.len() < 2
                    || !group
                        .owners
                        .iter()
                        .all(|owner| snapshot_roots.contains(owner))
                {
                    continue;
                }
                let title = group
                    .owners
                    .iter()
                    .map(|root| owner_short(&info, *root))
                    .collect::<Vec<_>>()
                    .join(" + ");
                let mut details: Vec<String> = group
                    .owners
                    .iter()
                    .map(|root| owner_detail(&info, *root))
                    .collect();
                details.push(format!(
                    "{} in this group is freed only when all of these snapshots are selected.",
                    crate::format::format_bytes(group.bytes)
                ));
                entries.push(BucketEntry {
                    title,
                    bytes: group.bytes,
                    details,
                });
            }
        }
        BucketKind::Unexplained => {
            entries.push(BucketEntry {
                title: "Unexplained data".to_string(),
                bytes: index.totals.unexplained_data_bytes,
                details: vec![
                    "Data extent bytes the scan could not attribute to any owner group."
                        .to_string(),
                    "This data is never reported as freed by deleting snapshots.".to_string(),
                    format!(
                        "Metadata used: {} · System used: {}",
                        crate::format::format_bytes(index.totals.metadata_used_bytes),
                        crate::format::format_bytes(index.totals.system_used_bytes)
                    ),
                ],
            });
        }
    }

    entries.sort_by(|left, right| {
        right
            .bytes
            .cmp(&left.bytes)
            .then_with(|| left.title.cmp(&right.title))
    });
    entries
}

/// One root belonging to a logical snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRoot {
    /// Btrfs root id.
    pub root_id: u64,
    /// Absolute subvolume path as discovered by the scan.
    pub path: String,
}

/// A logical snapshot shown as one timeline item.
///
/// Snapper snapshots are one item each. Timeshift entries sharing the same
/// `(config, display_name, timestamp)` collapse into one logical snapshot with
/// multiple root ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalSnapshot {
    /// Stable identity key used for deterministic tie-breaking.
    pub key: String,
    /// Snapshot manager name.
    pub manager: String,
    /// Manager config name, when present.
    pub config: Option<String>,
    /// Human-readable display name.
    pub display_name: String,
    /// Snapshot timestamp string, when present.
    pub timestamp: Option<String>,
    /// Snapshot description, when present.
    pub description: Option<String>,
    /// Root ids and paths participating in this logical snapshot.
    pub roots: Vec<SnapshotRoot>,
}

impl LogicalSnapshot {
    /// Iterate over this logical snapshot's root ids.
    pub fn root_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.roots.iter().map(|root| root.root_id)
    }

    /// True when every root of this logical snapshot is selected.
    pub fn is_fully_selected(&self, selection: &BTreeSet<u64>) -> bool {
        !self.roots.is_empty()
            && self
                .roots
                .iter()
                .all(|root| selection.contains(&root.root_id))
    }

    /// True when some but not all roots are selected.
    pub fn is_partially_selected(&self, selection: &BTreeSet<u64>) -> bool {
        self.roots
            .iter()
            .any(|root| selection.contains(&root.root_id))
            && !self.is_fully_selected(selection)
    }

    /// Manager/config label for display.
    pub fn manager_label(&self) -> String {
        match &self.config {
            Some(config) => format!("{}/{}", self.manager, config),
            None => self.manager.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum GroupKey {
    Single {
        id: String,
        root_id: u64,
    },
    Timeshift {
        config: Option<String>,
        display_name: String,
        timestamp: Option<String>,
    },
}

fn group_key(snapshot: &lastref_core::Snapshot) -> GroupKey {
    if snapshot.manager == "timeshift" {
        GroupKey::Timeshift {
            config: snapshot.config.clone(),
            display_name: snapshot.display_name.clone(),
            timestamp: snapshot.timestamp.clone(),
        }
    } else {
        GroupKey::Single {
            id: snapshot.id.clone(),
            root_id: snapshot.root_id,
        }
    }
}

fn key_string(key: &GroupKey) -> String {
    match key {
        GroupKey::Single { id, root_id } => format!("snapshot:{id}:{root_id}"),
        GroupKey::Timeshift {
            config,
            display_name,
            timestamp,
        } => format!(
            "timeshift:{}:{}:{}",
            config.as_deref().unwrap_or(""),
            display_name,
            timestamp.as_deref().unwrap_or("")
        ),
    }
}

fn numeric_name(display_name: &str) -> i64 {
    display_name.trim().parse::<i64>().unwrap_or(i64::MAX)
}

fn sort_key(item: &LogicalSnapshot) -> (u8, i64, u32, i64, String, String) {
    match item.timestamp.as_deref().and_then(parse_rfc3339_utc) {
        Some((seconds, nanos)) => (
            0,
            seconds,
            nanos,
            numeric_name(&item.display_name),
            item.display_name.clone(),
            item.key.clone(),
        ),
        None => (
            1,
            0,
            0,
            numeric_name(&item.display_name),
            item.display_name.clone(),
            item.key.clone(),
        ),
    }
}

/// Build logical timeline items sorted deterministically.
///
/// Snapshots with a parseable RFC 3339 timestamp sort chronologically first
/// (oldest first). Snapshots without one sort after them by numeric display
/// name, display name, and stable key.
pub fn logical_snapshots(index: &Index) -> Vec<LogicalSnapshot> {
    let mut grouped: BTreeMap<GroupKey, Vec<&lastref_core::Snapshot>> = BTreeMap::new();
    for snapshot in &index.snapshots {
        grouped
            .entry(group_key(snapshot))
            .or_default()
            .push(snapshot);
    }

    let mut items: Vec<LogicalSnapshot> = grouped
        .into_iter()
        .map(|(key, mut snapshots)| {
            snapshots.sort_by(|a, b| {
                a.root_id
                    .cmp(&b.root_id)
                    .then_with(|| a.path.cmp(&b.path))
                    .then_with(|| a.id.cmp(&b.id))
            });
            let first = snapshots[0];
            let description = snapshots
                .iter()
                .filter_map(|snapshot| snapshot.description.as_deref())
                .map(str::trim)
                .find(|text| !text.is_empty())
                .map(str::to_string);
            LogicalSnapshot {
                key: key_string(&key),
                manager: first.manager.clone(),
                config: first.config.clone(),
                display_name: first.display_name.clone(),
                timestamp: first.timestamp.clone(),
                description,
                roots: snapshots
                    .iter()
                    .map(|snapshot| SnapshotRoot {
                        root_id: snapshot.root_id,
                        path: snapshot.path.clone(),
                    })
                    .collect(),
            }
        })
        .collect();

    items.sort_by_key(sort_key);
    items
}

/// Toggle a logical snapshot: fully selected removes all its roots, otherwise
/// selects all of its roots (including completing a partial selection).
pub fn toggle_logical(selection: &mut BTreeSet<u64>, item: &LogicalSnapshot) {
    if item.is_fully_selected(selection) {
        for root in &item.roots {
            selection.remove(&root.root_id);
        }
    } else {
        for root in &item.roots {
            selection.insert(root.root_id);
        }
    }
}

/// Invert every root in the timeline: selected roots become unselected and
/// unselected roots become selected.
pub fn invert_selection(selection: &mut BTreeSet<u64>, items: &[LogicalSnapshot]) {
    for item in items {
        for root in &item.roots {
            if !selection.remove(&root.root_id) {
                selection.insert(root.root_id);
            }
        }
    }
}

/// Select or clear all roots in the timeline.
pub fn set_all_selected(selection: &mut BTreeSet<u64>, items: &[LogicalSnapshot], selected: bool) {
    selection.clear();
    if selected {
        for item in items {
            for root in &item.roots {
                selection.insert(root.root_id);
            }
        }
    }
}

/// A generated read-only Timeshift delete command and the roots it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeshiftCommand {
    /// Logical snapshot display name.
    pub display_name: String,
    /// Suggested command string.
    pub command: String,
    /// Root paths covered by this logical snapshot.
    pub root_paths: Vec<String>,
}

/// Read-only delete command suggestions for a selection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeleteCommands {
    /// Suggested Snapper commands in timeline order.
    pub snapper: Vec<String>,
    /// Suggested Timeshift commands in timeline order (fully selected groups).
    pub timeshift: Vec<TimeshiftCommand>,
    /// Display names of partially selected Timeshift snapshots.
    pub timeshift_partial: Vec<String>,
    /// Manager-independent subvolume delete commands for selected roots.
    pub subvolumes: Vec<String>,
}

/// Generate deterministic read-only delete suggestions for selected root ids.
pub fn delete_commands(index: &Index, selection: &BTreeSet<u64>) -> DeleteCommands {
    let items = logical_snapshots(index);
    let snapshot_roots = index.snapshot_root_ids();
    let selected: BTreeSet<u64> = selection
        .iter()
        .copied()
        .filter(|root_id| snapshot_roots.contains(root_id))
        .collect();
    let snapshots_by_root: BTreeMap<u64, &lastref_core::Snapshot> = index
        .snapshots
        .iter()
        .map(|snapshot| (snapshot.root_id, snapshot))
        .collect();

    let mut commands = DeleteCommands::default();

    for item in &items {
        let selected_here: Vec<u64> = item
            .roots
            .iter()
            .filter(|root| selected.contains(&root.root_id))
            .map(|root| root.root_id)
            .collect();
        if selected_here.is_empty() {
            continue;
        }
        let full = selected_here.len() == item.roots.len();

        if item.manager == "timeshift" {
            if full {
                let root_paths = item.roots.iter().map(|root| root.path.clone()).collect();
                commands.timeshift.push(TimeshiftCommand {
                    display_name: item.display_name.clone(),
                    command: format!(
                        "sudo timeshift --delete --snapshot {}",
                        shell_quote(&item.display_name)
                    ),
                    root_paths,
                });
            } else {
                commands.timeshift_partial.push(item.display_name.clone());
            }
        } else if item.manager == "snapper" {
            for root_id in &selected_here {
                if let Some(snapshot) = snapshots_by_root.get(root_id) {
                    let display_name = shell_quote(&snapshot.display_name);
                    if let Some(config) = &snapshot.config {
                        commands.snapper.push(format!(
                            "sudo snapper -c {} delete {}",
                            shell_quote(config),
                            display_name
                        ));
                    } else if snapshot.display_name.trim().parse::<u64>().is_ok() {
                        commands
                            .snapper
                            .push(format!("sudo snapper delete {display_name}"));
                    }
                }
            }
        }

        for root in &item.roots {
            if selected.contains(&root.root_id) {
                commands.subvolumes.push(format!(
                    "sudo btrfs subvolume delete {}",
                    shell_quote(&root.path)
                ));
            }
        }
    }

    commands.subvolumes.sort();
    commands.subvolumes.dedup();
    commands
}

/// Quote an argument for a POSIX shell when needed.
pub fn shell_quote(value: &str) -> String {
    let safe = !value.is_empty()
        && !value.starts_with('-')
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '/' | '.' | '_' | '-' | ':' | '@' | '%' | '+' | '=' | ',')
        });
    if safe {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

/// Sort order for the detail view entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailSort {
    /// Largest total bytes first.
    SizeDesc,
    /// Largest exclusive bytes first.
    ExclusiveDesc,
    /// Largest shared bytes first.
    SharedDesc,
    /// Path ascending.
    PathAsc,
}

impl DetailSort {
    /// Cycle to the next sort mode.
    pub fn next(self) -> Self {
        match self {
            Self::SizeDesc => Self::ExclusiveDesc,
            Self::ExclusiveDesc => Self::SharedDesc,
            Self::SharedDesc => Self::PathAsc,
            Self::PathAsc => Self::SizeDesc,
        }
    }

    /// Short display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::SizeDesc => "size",
            Self::ExclusiveDesc => "exclusive",
            Self::SharedDesc => "shared",
            Self::PathAsc => "path",
        }
    }
}

/// Aggregated information about a root that has file detail records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailRootInfo {
    /// Btrfs root id.
    pub root_id: u64,
    /// Human-readable label (snapshot name/manager or live path).
    pub label: String,
    /// Subvolume path for context.
    pub path: String,
    /// Number of file records for this root.
    pub file_count: usize,
    /// Sum of file bytes (saturating; shared data is per-file as recorded).
    pub total_bytes: u64,
}

/// Whether an entry is an aggregated folder or a file record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetailEntryKind {
    /// Aggregated immediate child directory (recursive over its subtree).
    Folder {
        /// Number of file records under this folder.
        file_count: usize,
    },
    /// A single file record from the index.
    File {
        /// Root id owning the file record.
        root_id: u64,
    },
}

/// One row in the detail view list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailEntry {
    /// Absolute path within the root (`/dir` or `/dir/file`).
    pub path: String,
    /// Final path segment shown in the list.
    pub name: String,
    /// Deduplicated allocated bytes (for folders, summed over files).
    pub bytes: u64,
    /// Exclusive bytes (for folders, summed over files).
    pub exclusive_bytes: u64,
    /// Shared bytes (for folders, summed over files).
    pub shared_bytes: u64,
    /// Folder or file kind.
    pub kind: DetailEntryKind,
}

/// Roots that have at least one file detail record, ordered by root id.
pub fn detail_roots(index: &Index) -> Vec<DetailRootInfo> {
    let mut stats: BTreeMap<u64, (usize, u64)> = BTreeMap::new();
    for file in &index.files {
        let entry = stats.entry(file.root_id).or_insert((0, 0));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(file.bytes);
    }

    let mut labels: BTreeMap<u64, (String, String)> = BTreeMap::new();
    for item in logical_snapshots(index) {
        for root in &item.roots {
            labels.entry(root.root_id).or_insert_with(|| {
                (
                    format!("{} [{}]", item.display_name, item.manager_label()),
                    root.path.clone(),
                )
            });
        }
    }
    for live in &index.live_roots {
        labels
            .entry(live.root_id)
            .or_insert_with(|| (format!("live {}", live.path), live.path.clone()));
    }

    stats
        .into_iter()
        .map(|(root_id, (file_count, total_bytes))| {
            let (label, path) = labels
                .get(&root_id)
                .cloned()
                .unwrap_or_else(|| (format!("root {root_id}"), String::new()));
            DetailRootInfo {
                root_id,
                label,
                path,
                file_count,
                total_bytes,
            }
        })
        .collect()
}

/// Aggregate entries for `dir` within `root_id`.
///
/// Immediate child folders aggregate all files in their subtree; immediate
/// child files use the core record's bytes/exclusive/shared values directly.
/// Shared extents are counted per referencing file/root and hardlinks are
/// separate file records, so folder sums can exceed the extent-group totals.
/// `filter` does a case-insensitive substring match on the entry path.
pub fn detail_entries(
    index: &Index,
    root_id: u64,
    dir: &str,
    filter: &str,
    sort: DetailSort,
) -> Vec<DetailEntry> {
    let dir = normalize_dir(dir);
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    let needle = filter.trim().to_lowercase();

    let mut folders: BTreeMap<String, (String, u64, u64, u64, usize)> = BTreeMap::new();
    let mut files: Vec<DetailEntry> = Vec::new();

    for file in &index.files {
        if file.root_id != root_id {
            continue;
        }
        let path = if file.path.starts_with('/') {
            file.path.clone()
        } else {
            format!("/{}", file.path)
        };
        let remainder = if prefix.is_empty() {
            path.strip_prefix('/').unwrap_or(&path)
        } else {
            match path.strip_prefix(&prefix) {
                Some(remainder) => remainder,
                None => continue,
            }
        };
        if remainder.is_empty() {
            continue;
        }

        if let Some(slash) = remainder.find('/') {
            let segment = &remainder[..slash];
            if segment.is_empty() {
                continue;
            }
            let folder_path = if dir.is_empty() {
                format!("/{segment}")
            } else {
                format!("{dir}/{segment}")
            };
            let stats = folders
                .entry(folder_path)
                .or_insert_with(|| (segment.to_string(), 0, 0, 0, 0));
            stats.1 = stats.1.saturating_add(file.bytes);
            stats.2 = stats.2.saturating_add(file.exclusive_bytes);
            stats.3 = stats.3.saturating_add(file.shared_bytes);
            stats.4 += 1;
        } else {
            files.push(DetailEntry {
                path: path.clone(),
                name: remainder.to_string(),
                bytes: file.bytes,
                exclusive_bytes: file.exclusive_bytes,
                shared_bytes: file.shared_bytes,
                kind: DetailEntryKind::File {
                    root_id: file.root_id,
                },
            });
        }
    }

    let mut entries: Vec<DetailEntry> = folders
        .into_iter()
        .map(
            |(path, (name, bytes, exclusive_bytes, shared_bytes, file_count))| DetailEntry {
                path,
                name,
                bytes,
                exclusive_bytes,
                shared_bytes,
                kind: DetailEntryKind::Folder { file_count },
            },
        )
        .chain(files)
        .collect();

    if !needle.is_empty() {
        entries.retain(|entry| entry.path.to_lowercase().contains(&needle));
    }

    entries.sort_by(|left, right| match sort {
        DetailSort::SizeDesc => right
            .bytes
            .cmp(&left.bytes)
            .then_with(|| right.exclusive_bytes.cmp(&left.exclusive_bytes))
            .then_with(|| left.path.cmp(&right.path)),
        DetailSort::ExclusiveDesc => right
            .exclusive_bytes
            .cmp(&left.exclusive_bytes)
            .then_with(|| right.bytes.cmp(&left.bytes))
            .then_with(|| left.path.cmp(&right.path)),
        DetailSort::SharedDesc => right
            .shared_bytes
            .cmp(&left.shared_bytes)
            .then_with(|| right.bytes.cmp(&left.bytes))
            .then_with(|| left.path.cmp(&right.path)),
        DetailSort::PathAsc => left.path.cmp(&right.path),
    });
    entries
}

/// Normalize a directory path within a root: `""` for root, `/a/b` otherwise.
pub fn normalize_dir(dir: &str) -> String {
    let trimmed = dir.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

/// Parent directory of a normalized directory path, or `None` at root.
pub fn parent_dir(dir: &str) -> Option<String> {
    let normalized = normalize_dir(dir);
    if normalized.is_empty() {
        return None;
    }
    match normalized.rfind('/') {
        Some(0) | None => Some(String::new()),
        Some(index) => Some(normalized[..index].to_string()),
    }
}

/// Parse an RFC 3339 timestamp into `(unix_seconds, nanoseconds)`.
fn parse_rfc3339_utc(raw: &str) -> Option<(i64, u32)> {
    let text = raw.trim();
    if !text.is_ascii() {
        return None;
    }
    let bytes = text.as_bytes();
    if bytes.len() < 20 {
        return None;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't' | b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = parse_digits(&text[0..4])? as i64;
    let month = parse_digits(&text[5..7])?;
    let day = parse_digits(&text[8..10])?;
    let hour = parse_digits(&text[11..13])?;
    let minute = parse_digits(&text[14..16])?;
    let second = parse_digits(&text[17..19])?;
    if !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }

    let mut index = 19usize;
    let mut nanos = 0u32;
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        let start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == start {
            return None;
        }
        let digits = &text[start..index];
        let keep = digits.len().min(9);
        let mut value: u32 = digits[..keep].parse().ok()?;
        for _ in keep..9 {
            value = value.checked_mul(10)?;
        }
        nanos = value;
    }

    if index >= bytes.len() {
        return None;
    }
    let offset_seconds: i64 = if matches!(bytes[index], b'Z' | b'z') {
        index += 1;
        0
    } else if matches!(bytes[index], b'+' | b'-') {
        let sign = if bytes[index] == b'-' { -1 } else { 1 };
        index += 1;
        if index + 5 > bytes.len() || bytes[index + 2] != b':' {
            return None;
        }
        let offset_hour = parse_digits(&text[index..index + 2])? as i64;
        let offset_minute = parse_digits(&text[index + 3..index + 5])? as i64;
        if offset_hour > 23 || offset_minute > 59 {
            return None;
        }
        index += 5;
        sign * (offset_hour * 3600 + offset_minute * 60)
    } else {
        return None;
    };
    if index != bytes.len() {
        return None;
    }

    let days = days_from_civil(year, month, day);
    let seconds =
        days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second.min(59))
            - offset_seconds;
    Some((seconds, nanos))
}

fn parse_digits(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month_index = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * month_index + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use lastref_core::{Filesystem, LiveRoot, Snapshot, Totals};

    const V2_FIXTURE: &str = include_str!("../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn snapshot(
        id: &str,
        root_id: u64,
        manager: &str,
        config: Option<&str>,
        display_name: &str,
        timestamp: Option<&str>,
        path: &str,
    ) -> Snapshot {
        Snapshot {
            id: id.to_string(),
            root_id,
            parent_root_id: None,
            source_root_id: None,
            parent_uuid: None,
            path: path.to_string(),
            manager: manager.to_string(),
            config: config.map(str::to_string),
            display_name: display_name.to_string(),
            timestamp: timestamp.map(str::to_string),
            description: None,
        }
    }

    fn empty_index(snapshots: Vec<Snapshot>, live_roots: Vec<LiveRoot>) -> Index {
        Index {
            scanned_at: "2026-12-29T12:00:00Z".to_string(),
            filesystem: Filesystem {
                uuid: "11111111-2222-3333-4444-555555555555".to_string(),
                mountpoint: "/".to_string(),
                generation_start: 1,
                generation_end: 1,
                stale: false,
            },
            snapshots,
            live_roots,
            totals: Totals::default(),
            groups: Vec::new(),
            metadata_groups: Vec::new(),
            files: Vec::new(),
        }
    }

    #[test]
    fn opening_buckets_for_fixture_match_totals() {
        let buckets = opening_buckets(&fixture());
        assert_eq!(buckets.live_bytes, 6144);
        assert_eq!(buckets.one_snapshot_bytes, 2048);
        assert_eq!(buckets.shared_snapshot_bytes, 4096);
        assert_eq!(buckets.unexplained_data_bytes, 4096);
        assert_eq!(buckets.bucket_sum, 16384);
        assert_eq!(buckets.data_used_bytes, 16384);
        assert_eq!(buckets.accounted_data_bytes, 12288);
        assert!(buckets.consistent);
        assert_eq!(buckets.metadata_used_bytes, 8192);
        assert_eq!(buckets.system_used_bytes, 64);
    }

    #[test]
    fn opening_buckets_detect_inconsistent_stale_totals() {
        let mut index = fixture();
        index.filesystem.stale = true;
        index.totals.data_used_bytes += 100;
        let buckets = opening_buckets(&index);
        assert_eq!(buckets.bucket_sum, 16384);
        assert_eq!(buckets.data_used_bytes, 16484);
        assert!(!buckets.consistent);
    }

    #[test]
    fn opening_buckets_handle_empty_index() {
        let buckets = opening_buckets(&empty_index(Vec::new(), Vec::new()));
        assert_eq!(buckets.bucket_sum, 0);
        assert_eq!(buckets.data_used_bytes, 0);
        assert!(buckets.consistent);
    }

    #[test]
    fn bucket_entries_break_down_each_bucket() {
        let index = fixture();
        let live = bucket_entries(&index, BucketKind::Live);
        assert_eq!(live.len(), 2);
        assert_eq!(live[0].bytes, 4096);
        assert_eq!(live[0].title, "live / + snap 1");
        assert!(live[0].details.iter().any(|line| line.contains("root 256")));
        assert_eq!(live[1].bytes, 2048);
        assert_eq!(live[1].title, "live /");

        let one = bucket_entries(&index, BucketKind::OneSnapshot);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].title, "snap 1");
        assert_eq!(one[0].bytes, 2048);

        let shared = bucket_entries(&index, BucketKind::Shared);
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].title, "snap 1 + snap 2");
        assert_eq!(shared[0].bytes, 4096);
        assert!(
            shared[0]
                .details
                .iter()
                .any(|line| line.contains("freed only"))
        );

        let unexplained = bucket_entries(&index, BucketKind::Unexplained);
        assert_eq!(unexplained.len(), 1);
        assert_eq!(unexplained[0].bytes, 4096);
    }

    #[test]
    fn bucket_kinds_have_labels_and_order() {
        assert_eq!(BucketKind::ALL.len(), 4);
        assert_eq!(BucketKind::Live.label(), "Live data");
        assert_eq!(BucketKind::Shared.short_label(), "Shared");
        assert_eq!(BucketKind::Unexplained.label(), "Unexplained");
    }

    #[test]
    fn logical_snapshots_for_snapper_fixture_are_sorted() {
        let items = logical_snapshots(&fixture());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].display_name, "1");
        assert_eq!(items[0].root_ids().collect::<Vec<_>>(), vec![257]);
        assert_eq!(items[1].display_name, "2");
        assert_eq!(items[0].manager_label(), "snapper/root");
    }

    #[test]
    fn timeshift_multi_root_snapshots_are_grouped() {
        let index = empty_index(
            vec![
                snapshot(
                    "timeshift:@:2026-01-02",
                    300,
                    "timeshift",
                    None,
                    "2026-01-02_10-00-00",
                    Some("2026-01-02T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@",
                ),
                snapshot(
                    "timeshift:@home:2026-01-02",
                    301,
                    "timeshift",
                    None,
                    "2026-01-02_10-00-00",
                    Some("2026-01-02T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@home",
                ),
                snapshot(
                    "timeshift:@:2026-01-01",
                    298,
                    "timeshift",
                    None,
                    "2026-01-01_10-00-00",
                    Some("2026-01-01T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-01_10-00-00/@",
                ),
            ],
            Vec::new(),
        );
        let items = logical_snapshots(&index);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].display_name, "2026-01-01_10-00-00");
        let grouped = &items[1];
        assert_eq!(grouped.display_name, "2026-01-02_10-00-00");
        assert_eq!(grouped.root_ids().collect::<Vec<_>>(), vec![300, 301]);
        assert_eq!(grouped.roots.len(), 2);
        assert_eq!(grouped.manager, "timeshift");
    }

    #[test]
    fn timeshift_entries_with_inconsistent_timestamps_stay_separate() {
        let index = empty_index(
            vec![
                snapshot(
                    "a",
                    300,
                    "timeshift",
                    None,
                    "same-name",
                    Some("2026-01-02T10:00:00Z"),
                    "/a",
                ),
                snapshot(
                    "b",
                    301,
                    "timeshift",
                    None,
                    "same-name",
                    Some("2026-01-03T10:00:00Z"),
                    "/b",
                ),
            ],
            Vec::new(),
        );
        let items = logical_snapshots(&index);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].root_ids().collect::<Vec<_>>(), vec![300]);
        assert_eq!(items[1].root_ids().collect::<Vec<_>>(), vec![301]);
    }

    #[test]
    fn missing_timestamps_fall_back_to_numeric_display_name_then_key() {
        let index = empty_index(
            vec![
                snapshot("s10", 10, "snapper", Some("root"), "10", None, "/10"),
                snapshot("s2", 2, "snapper", Some("root"), "2", None, "/2"),
                snapshot("s1", 1, "snapper", Some("root"), "1", None, "/1"),
                snapshot(
                    "ts",
                    5,
                    "snapper",
                    Some("root"),
                    "ts",
                    Some("2026-01-01T00:00:00Z"),
                    "/ts",
                ),
            ],
            Vec::new(),
        );
        let items = logical_snapshots(&index);
        let names: Vec<&str> = items.iter().map(|i| i.display_name.as_str()).collect();
        assert_eq!(names, vec!["ts", "1", "2", "10"]);
    }

    #[test]
    fn timestamps_with_offsets_sort_chronologically() {
        let index = empty_index(
            vec![
                snapshot(
                    "later-offset",
                    1,
                    "snapper",
                    Some("root"),
                    "a",
                    Some("2026-01-01T12:00:00+02:00"),
                    "/a",
                ),
                snapshot(
                    "earlier",
                    2,
                    "snapper",
                    Some("root"),
                    "b",
                    Some("2026-01-01T09:00:00Z"),
                    "/b",
                ),
            ],
            Vec::new(),
        );
        let items = logical_snapshots(&index);
        assert_eq!(items[0].display_name, "b");
        assert_eq!(items[1].display_name, "a");
    }

    #[test]
    fn parse_rfc3339_handles_offsets_and_fractions() {
        assert_eq!(parse_rfc3339_utc("1970-01-01T00:00:00Z"), Some((0, 0)));
        assert_eq!(
            parse_rfc3339_utc("1970-01-01T00:00:00.5Z"),
            Some((0, 500_000_000))
        );
        assert_eq!(parse_rfc3339_utc("1970-01-01T02:00:00+02:00"), Some((0, 0)));
        // Known epoch values checked against `date -u -d`.
        assert_eq!(
            parse_rfc3339_utc("2026-12-29T11:30:00Z"),
            Some((1_798_543_800, 0))
        );
        assert_eq!(
            parse_rfc3339_utc("2024-02-29T00:00:00Z"),
            Some((1_709_164_800, 0))
        );
        assert_eq!(parse_rfc3339_utc("not a timestamp"), None);
        assert_eq!(parse_rfc3339_utc("2026-12-29T11:30:00"), None);
        // Invalid calendar dates and multi-byte input must be rejected safely.
        assert_eq!(parse_rfc3339_utc("2026-02-29T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_utc("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_utc("2026-01-00T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_utc("2026-12-29T00:00:00+日本"), None);
        assert_eq!(parse_rfc3339_utc("日本語のタイムスタンプ"), None);
    }

    #[test]
    fn toggle_logical_selects_and_clears_all_roots() {
        let index = empty_index(
            vec![
                snapshot("a", 10, "timeshift", None, "a", None, "/a"),
                snapshot("b", 11, "timeshift", None, "a", None, "/b"),
            ],
            Vec::new(),
        );
        let items = logical_snapshots(&index);
        let mut selection = BTreeSet::new();
        toggle_logical(&mut selection, &items[0]);
        assert_eq!(selection.iter().copied().collect::<Vec<_>>(), vec![10, 11]);
        assert!(items[0].is_fully_selected(&selection));
        assert!(!items[0].is_partially_selected(&selection));
        toggle_logical(&mut selection, &items[0]);
        assert!(selection.is_empty());
    }

    #[test]
    fn partial_selection_toggle_completes_logical_snapshot() {
        let index = empty_index(
            vec![
                snapshot("a", 10, "timeshift", None, "a", None, "/a"),
                snapshot("b", 11, "timeshift", None, "a", None, "/b"),
            ],
            Vec::new(),
        );
        let items = logical_snapshots(&index);
        let mut selection = BTreeSet::from([10]);
        assert!(items[0].is_partially_selected(&selection));
        assert!(!items[0].is_fully_selected(&selection));
        toggle_logical(&mut selection, &items[0]);
        assert_eq!(selection.iter().copied().collect::<Vec<_>>(), vec![10, 11]);
    }

    #[test]
    fn invert_and_set_all_selection() {
        let items = logical_snapshots(&fixture());
        let mut selection = BTreeSet::from([257]);
        invert_selection(&mut selection, &items);
        assert_eq!(selection.iter().copied().collect::<Vec<_>>(), vec![258]);
        set_all_selected(&mut selection, &items, true);
        assert_eq!(
            selection.iter().copied().collect::<Vec<_>>(),
            vec![257, 258]
        );
        set_all_selected(&mut selection, &items, false);
        assert!(selection.is_empty());
    }

    #[test]
    fn delete_commands_for_snapper_selection() {
        let index = fixture();
        let selection = BTreeSet::from([257, 258]);
        let commands = delete_commands(&index, &selection);
        assert_eq!(
            commands.snapper,
            vec![
                "sudo snapper -c root delete 1".to_string(),
                "sudo snapper -c root delete 2".to_string(),
            ]
        );
        assert_eq!(
            commands.subvolumes,
            vec![
                "sudo btrfs subvolume delete /.snapshots/1/snapshot".to_string(),
                "sudo btrfs subvolume delete /.snapshots/2/snapshot".to_string(),
            ]
        );
        assert!(commands.timeshift.is_empty());
    }

    #[test]
    fn delete_commands_for_timeshift_group_and_partial() {
        let index = empty_index(
            vec![
                snapshot(
                    "t1",
                    300,
                    "timeshift",
                    None,
                    "2026-01-02_10-00-00",
                    Some("2026-01-02T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@",
                ),
                snapshot(
                    "t2",
                    301,
                    "timeshift",
                    None,
                    "2026-01-02_10-00-00",
                    Some("2026-01-02T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@home",
                ),
                snapshot(
                    "t3",
                    302,
                    "timeshift",
                    None,
                    "2026-01-03_10-00-00",
                    Some("2026-01-03T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-03_10-00-00/@",
                ),
                snapshot(
                    "t4",
                    303,
                    "timeshift",
                    None,
                    "2026-01-03_10-00-00",
                    Some("2026-01-03T10:00:00Z"),
                    "/timeshift-btrfs/snapshots/2026-01-03_10-00-00/@home",
                ),
            ],
            Vec::new(),
        );

        let full = delete_commands(&index, &BTreeSet::from([300, 301]));
        assert_eq!(full.timeshift.len(), 1);
        assert_eq!(
            full.timeshift[0].command,
            "sudo timeshift --delete --snapshot 2026-01-02_10-00-00"
        );
        assert_eq!(
            full.timeshift[0].root_paths,
            vec![
                "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@".to_string(),
                "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@home".to_string(),
            ]
        );
        assert_eq!(full.subvolumes.len(), 2);

        let partial = delete_commands(&index, &BTreeSet::from([300, 302]));
        assert!(partial.timeshift.is_empty());
        assert_eq!(
            partial.timeshift_partial,
            vec![
                "2026-01-02_10-00-00".to_string(),
                "2026-01-03_10-00-00".to_string()
            ]
        );
        assert_eq!(partial.subvolumes.len(), 2);
    }

    #[test]
    fn delete_commands_ignore_live_and_unknown_root_ids() {
        let index = fixture();
        let selection = BTreeSet::from([256, 999, 257]);
        let commands = delete_commands(&index, &selection);
        assert_eq!(commands.snapper, vec!["sudo snapper -c root delete 1"]);
        assert_eq!(commands.subvolumes.len(), 1);
    }

    #[test]
    fn snapper_command_without_config_falls_back_to_path_when_not_numeric() {
        let index = empty_index(
            vec![
                snapshot("a", 1, "snapper", None, "1", None, "/.snapshots/1/snapshot"),
                snapshot(
                    "b",
                    2,
                    "snapper",
                    None,
                    "daily",
                    None,
                    "/.snapshots/daily/snapshot",
                ),
            ],
            Vec::new(),
        );
        let commands = delete_commands(&index, &BTreeSet::from([1, 2]));
        assert_eq!(commands.snapper, vec!["sudo snapper delete 1"]);
        assert_eq!(commands.subvolumes.len(), 2);
    }

    #[test]
    fn shell_quote_handles_special_characters() {
        assert_eq!(shell_quote("root"), "root");
        assert_eq!(shell_quote("2026-01-02_10-00-00"), "2026-01-02_10-00-00");
        assert_eq!(shell_quote("/a b/c"), "'/a b/c'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(shell_quote(""), "''");
        assert_eq!(shell_quote("-rf"), "'-rf'");
    }

    #[test]
    fn delete_commands_quote_unsafe_names() {
        let mut snap = snapshot(
            "a",
            1,
            "snapper",
            Some("root home"),
            "1",
            None,
            "/.snapshots/1/snapshot",
        );
        snap.description = None;
        let index = empty_index(vec![snap], Vec::new());
        let commands = delete_commands(&index, &BTreeSet::from([1]));
        assert_eq!(
            commands.snapper,
            vec!["sudo snapper -c 'root home' delete 1"]
        );
    }

    #[test]
    fn detail_roots_are_summarized_and_labelled() {
        let roots = detail_roots(&fixture());
        assert_eq!(roots.len(), 3);
        assert_eq!(roots[0].root_id, 256);
        assert_eq!(roots[0].label, "live /");
        assert_eq!(roots[0].file_count, 2);
        assert_eq!(roots[0].total_bytes, 10240);
        assert_eq!(roots[1].root_id, 257);
        assert_eq!(roots[1].label, "1 [snapper/root]");
        assert_eq!(roots[1].total_bytes, 8192);
        assert_eq!(roots[2].root_id, 258);
        assert_eq!(roots[2].total_bytes, 1024);
    }

    #[test]
    fn detail_entries_lists_folders_and_files_with_sorting() {
        let index = fixture();
        let entries = detail_entries(&index, 256, "", "", DetailSort::SizeDesc);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, "/file.bin");
        assert_eq!(entries[0].bytes, 8192);
        assert_eq!(entries[0].exclusive_bytes, 4096);
        assert_eq!(entries[0].shared_bytes, 4096);
        assert_eq!(entries[0].kind, DetailEntryKind::File { root_id: 256 });
        assert_eq!(entries[1].path, "/dir");
        assert_eq!(entries[1].name, "dir");
        assert_eq!(entries[1].bytes, 2048);
        assert_eq!(entries[1].kind, DetailEntryKind::Folder { file_count: 1 });

        let path_sorted = detail_entries(&index, 256, "", "", DetailSort::PathAsc);
        assert_eq!(path_sorted[0].path, "/dir");
        assert_eq!(path_sorted[1].path, "/file.bin");

        let inside = detail_entries(&index, 256, "/dir", "", DetailSort::SizeDesc);
        assert_eq!(inside.len(), 1);
        assert_eq!(inside[0].path, "/dir/other.bin");
        assert_eq!(inside[0].bytes, 2048);
        assert!(detail_entries(&index, 256, "dir", "", DetailSort::SizeDesc).len() == 1);
    }

    #[test]
    fn detail_entries_filter_is_case_insensitive_path_substring() {
        let index = fixture();
        let filtered = detail_entries(&index, 256, "", "FILE", DetailSort::SizeDesc);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].path, "/file.bin");
        let dir_match = detail_entries(&index, 256, "", "DIR", DetailSort::SizeDesc);
        assert_eq!(dir_match.len(), 1);
        assert_eq!(dir_match[0].path, "/dir");
        let inner = detail_entries(&index, 256, "/dir", "other", DetailSort::SizeDesc);
        assert_eq!(inner.len(), 1);
        assert!(detail_entries(&index, 256, "", "zzz", DetailSort::SizeDesc).is_empty());
    }

    #[test]
    fn detail_entries_aggregate_nested_folders_and_hardlinks() {
        let mut index = empty_index(Vec::new(), Vec::new());
        index.files = vec![
            lastref_core::FileDetail {
                root_id: 1,
                path: "/a/b/one".to_string(),
                bytes: 100,
                exclusive_bytes: 60,
                shared_bytes: 40,
            },
            lastref_core::FileDetail {
                root_id: 1,
                path: "/a/b/two".to_string(),
                bytes: 200,
                exclusive_bytes: 100,
                shared_bytes: 100,
            },
            lastref_core::FileDetail {
                root_id: 1,
                path: "/a/c/three".to_string(),
                bytes: 50,
                exclusive_bytes: 50,
                shared_bytes: 0,
            },
            lastref_core::FileDetail {
                root_id: 1,
                path: "/a/f".to_string(),
                bytes: 25,
                exclusive_bytes: 25,
                shared_bytes: 0,
            },
            lastref_core::FileDetail {
                root_id: 1,
                path: "/top".to_string(),
                bytes: 999,
                exclusive_bytes: 999,
                shared_bytes: 0,
            },
            // Two hardlink paths must each count as a file record.
            lastref_core::FileDetail {
                root_id: 1,
                path: "/h/link1".to_string(),
                bytes: 500,
                exclusive_bytes: 500,
                shared_bytes: 0,
            },
            lastref_core::FileDetail {
                root_id: 1,
                path: "/h/link2".to_string(),
                bytes: 500,
                exclusive_bytes: 500,
                shared_bytes: 0,
            },
        ];
        let entries = detail_entries(&index, 1, "", "", DetailSort::PathAsc);
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, vec!["/a", "/h", "/top"]);
        assert_eq!(entries[0].bytes, 375);
        assert_eq!(entries[0].exclusive_bytes, 235);
        assert_eq!(entries[0].shared_bytes, 140);
        assert_eq!(entries[0].kind, DetailEntryKind::Folder { file_count: 4 });
        assert_eq!(entries[1].bytes, 1000);
        assert_eq!(entries[1].kind, DetailEntryKind::Folder { file_count: 2 });

        let a_entries = detail_entries(&index, 1, "/a", "", DetailSort::SizeDesc);
        let a_paths: Vec<&str> = a_entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(a_paths, vec!["/a/b", "/a/c", "/a/f"]);
        assert_eq!(a_entries[0].kind, DetailEntryKind::Folder { file_count: 2 });
        assert_eq!(a_entries[0].bytes, 300);
    }

    #[test]
    fn detail_sort_modes_cycle_and_order_correctly() {
        assert_eq!(DetailSort::SizeDesc.next(), DetailSort::ExclusiveDesc);
        assert_eq!(DetailSort::ExclusiveDesc.next(), DetailSort::SharedDesc);
        assert_eq!(DetailSort::SharedDesc.next(), DetailSort::PathAsc);
        assert_eq!(DetailSort::PathAsc.next(), DetailSort::SizeDesc);

        let mut index = empty_index(Vec::new(), Vec::new());
        index.files = vec![
            lastref_core::FileDetail {
                root_id: 1,
                path: "/file".to_string(),
                bytes: 300,
                exclusive_bytes: 10,
                shared_bytes: 90,
            },
            lastref_core::FileDetail {
                root_id: 1,
                path: "/dir/child".to_string(),
                bytes: 200,
                exclusive_bytes: 200,
                shared_bytes: 0,
            },
        ];
        assert_eq!(
            detail_entries(&index, 1, "", "", DetailSort::SizeDesc)[0].path,
            "/file"
        );
        assert_eq!(
            detail_entries(&index, 1, "", "", DetailSort::ExclusiveDesc)[0].path,
            "/dir"
        );
        assert_eq!(
            detail_entries(&index, 1, "", "", DetailSort::SharedDesc)[0].path,
            "/file"
        );
        assert_eq!(
            detail_entries(&index, 1, "", "", DetailSort::PathAsc)[0].path,
            "/dir"
        );
    }

    #[test]
    fn detail_helpers_normalize_and_parent() {
        assert_eq!(normalize_dir(""), "");
        assert_eq!(normalize_dir("/"), "");
        assert_eq!(normalize_dir("dir/sub/"), "/dir/sub");
        assert_eq!(normalize_dir("/dir/sub/"), "/dir/sub");
        assert_eq!(parent_dir(""), None);
        assert_eq!(parent_dir("/dir"), Some(String::new()));
        assert_eq!(parent_dir("/dir/sub"), Some("/dir".to_string()));
        assert_eq!(parent_dir("/dir/sub/"), Some("/dir".to_string()));
    }

    #[test]
    fn detail_roots_empty_without_file_records() {
        let index = empty_index(Vec::new(), Vec::new());
        assert!(detail_roots(&index).is_empty());
        assert!(detail_entries(&index, 1, "", "", DetailSort::SizeDesc).is_empty());
    }
}
