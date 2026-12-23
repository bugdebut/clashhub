//! The policy groups in the panel of the menu bar icon.
//!
//! The panel shows the policy groups of the main window in the same order:
//! the built-in default group first, the user's groups as they are stored, and
//! the built-in fallback group last. Each group carries its icon. The core is
//! asked on threads of its own, and the answer is kept in a global so closing
//! the panel never leaves the program waiting on anything.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gpui_kit::{App, AsyncApp};
use serde::Deserialize;

use crate::features::application_config::ApplicationSettings;
use crate::features::core_manager;
use crate::features::mihomo_controller::{self, CoreProxy, DelayError};
use crate::features::node_latency::board::{self, Record};
use crate::features::panel::group_icons;
use crate::features::policy_groups::{self, PolicyGroupHeader};
use crate::features::subscription_manager::store::default_database_path;

/// The height of the whole section of the policy groups in the panel.
pub const GROUPS_HEIGHT: f32 = 244.0;

/// One node of an exit group, as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelNode {
    /// The name the core knows the node by.
    pub name: String,
    /// The last measured delay in ms, when the core has one.
    pub delay: Option<u64>,
    /// Whether the core considers the node alive.
    pub alive: bool,
}

/// One member of a policy group, as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelMember {
    /// The name the core knows the member by.
    pub name: String,
    /// The last measured delay in ms, when the core has one.
    pub delay: Option<u64>,
    /// Whether the core considers the member alive.
    pub alive: bool,
    /// Whether the group points at this member right now.
    pub selected: bool,
    /// Whether the member is itself a group of the core (an exit group).
    pub is_group: bool,
    /// The node an exit group points at right now; the fixed node when the
    /// core has one, because that is the node the traffic goes through.
    pub current: Option<String>,
    /// The nodes an exit group holds, in the order of the runtime
    /// configuration. Empty for a plain node.
    pub nodes: Vec<PanelNode>,
}

/// The member the panel is switching right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelSelecting {
    /// The group the core is told to switch: a policy group or an exit group.
    pub group: String,
    /// The member the group should point at.
    pub member: String,
}

/// One policy group, as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelGroup {
    /// The name the core knows the group by.
    pub name: String,
    /// The address of the icon the group has in the main window.
    pub icon: Option<String>,
    /// The member the group points at right now.
    pub current: Option<String>,
    /// The delay of the member the group points at right now, in ms.
    pub delay: Option<u64>,
    /// The members of the group, in the order the runtime configuration holds
    /// them.
    pub members: Vec<PanelMember>,
}

/// What the panel knows about the policy groups.
///
/// It belongs to the host as a global, so the list stays there when the panel
/// is closed and opened again. The groups sit behind an `Arc` so a frame can
/// clone the state without copying every group and member.
#[derive(Clone, Debug, Default)]
pub struct PanelGroupsState {
    /// The policy groups of the running core.
    pub groups: Arc<Vec<PanelGroup>>,
    /// The group whose members are shown, when one is open.
    pub expanded: Option<String>,
    /// Whether the groups are being read.
    pub loading: bool,
    /// Whether the groups were read at least once.
    pub loaded: bool,
    /// Why the last action failed.
    pub error: Option<String>,
    /// The groups that are being tested right now; every test has its own
    /// request, so one group being tested does not hold up another.
    pub testing: Vec<String>,
    /// The group and member that are being picked right now.
    pub selecting: Option<PanelSelecting>,
    /// The generation of the background request, so a late answer does not
    /// overwrite the answer of a newer one.
    seq: u64,
}

impl gpui_kit::Global for PanelGroupsState {}

/// The name and icon of one policy group, in the order of the main window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupMeta {
    /// The name the core knows the group by.
    pub name: String,
    /// The address of the icon of the group, when it has one.
    pub icon: Option<String>,
}

/// The answer of the runtime configuration as far as the fallback metadata
/// goes.
#[derive(Deserialize)]
struct RuntimeGroups {
    #[serde(rename = "proxy-groups", default)]
    proxy_groups: Vec<RuntimeGroup>,
}

/// One entry of `proxy-groups` in the runtime configuration.
#[derive(Deserialize)]
struct RuntimeGroup {
    #[serde(default)]
    name: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    icon: Option<String>,
}

/// The selectable groups of the runtime configuration, as metadata.
///
/// This is the fallback when the database cannot be read; the normal path
/// reads the stored policy groups, so the order and the icons match the main
/// window.
pub fn runtime_meta(yaml: &str) -> Vec<GroupMeta> {
    let Ok(groups) = serde_yaml::from_str::<RuntimeGroups>(yaml) else {
        return Vec::new();
    };
    groups
        .proxy_groups
        .into_iter()
        .filter_map(|group| {
            let name = group.name?;
            let select = group
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("select"));
            if !select || name.eq_ignore_ascii_case("GLOBAL") {
                return None;
            }
            Some(GroupMeta {
                name,
                icon: group.icon.filter(|icon| !icon.is_empty()),
            })
        })
        .collect()
}

/// Orders the stored headers the way the policy tree of the main window does.
///
/// The built-in fallback group is split out, the built-in default group is
/// put first, and the fallback group is appended last.
pub fn order_headers(headers: &[PolicyGroupHeader]) -> Vec<GroupMeta> {
    let mut policies: Vec<(String, GroupMeta)> = Vec::new();
    let mut fallback = None;
    for header in headers {
        let meta = GroupMeta {
            name: header.name.clone(),
            icon: header.icon.clone(),
        };
        if header.id == crate::features::node_groups::FALLBACK_EXIT_ID {
            fallback = Some(meta);
        } else {
            policies.push((header.id.clone(), meta));
        }
    }
    if let Some(index) = policies
        .iter()
        .position(|(id, _)| id == policy_groups::DEFAULT_GROUP_ID)
    {
        let group = policies.remove(index);
        policies.insert(0, group);
    }
    let mut ordered: Vec<GroupMeta> = policies.into_iter().map(|(_, meta)| meta).collect();
    if let Some(fallback) = fallback {
        ordered.push(fallback);
    }
    ordered
}

/// Whether the proxy is a group the user can pick a member of.
fn is_selectable_group(proxy: &CoreProxy) -> bool {
    proxy.kind.eq_ignore_ascii_case("Selector")
        && !proxy.name.eq_ignore_ascii_case("GLOBAL")
        && !proxy.all.is_empty()
}

/// Builds the policy groups of the panel from what the core says and the
/// metadata of the policy groups of the main window.
///
/// Only the groups the main window lists are kept: the exit groups that the
/// runtime also writes are left out, and a group the main window has disabled
/// has no proxy in the core. A group the metadata does not name is left out,
/// so the order stays the one of the main window.
pub fn build_groups(proxies: &[CoreProxy], meta: &[GroupMeta]) -> Vec<PanelGroup> {
    let by_name: HashMap<&str, &CoreProxy> = proxies
        .iter()
        .map(|proxy| (proxy.name.as_str(), proxy))
        .collect();
    let mut seen = std::collections::HashSet::new();
    meta.iter()
        .filter_map(|group| {
            if !seen.insert(group.name.as_str()) {
                return None;
            }
            let proxy = by_name.get(group.name.as_str()).copied()?;
            if !is_selectable_group(proxy) {
                return None;
            }
            Some(group_from_proxy(proxy, &by_name, group.icon.clone()))
        })
        .collect()
}

/// One group of the core, together with the members it holds.
fn group_from_proxy(
    proxy: &CoreProxy,
    by_name: &HashMap<&str, &CoreProxy>,
    icon: Option<String>,
) -> PanelGroup {
    let current = proxy.fixed.clone().or_else(|| proxy.now.clone());
    let members = proxy
        .all
        .iter()
        .map(|name| {
            let target = by_name.get(name.as_str()).copied();
            let is_group = target.is_some_and(|proxy| proxy.is_group());
            let member_current = if is_group {
                target.and_then(|target| target.fixed.clone().or_else(|| target.now.clone()))
            } else {
                None
            };
            let nodes: Vec<PanelNode> = if is_group {
                target
                    .map(|target| {
                        target
                            .all
                            .iter()
                            .map(|node_name| {
                                let node = by_name.get(node_name.as_str()).copied();
                                PanelNode {
                                    name: node_name.clone(),
                                    delay: node.and_then(|node| node.delay),
                                    alive: node.map(|node| node.alive).unwrap_or(true),
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let delay = if is_group {
                member_current
                    .as_deref()
                    .and_then(|node_name| nodes.iter().find(|node| node.name == node_name))
                    .and_then(|node| node.delay)
                    .or_else(|| target.and_then(|target| target.delay))
            } else {
                target.and_then(|target| target.delay)
            };
            PanelMember {
                name: name.clone(),
                delay,
                alive: target.map(|proxy| proxy.alive).unwrap_or(true),
                selected: current.as_deref() == Some(name.as_str()),
                is_group,
                current: member_current,
                nodes,
            }
        })
        .collect::<Vec<PanelMember>>();
    let current_delay = members
        .iter()
        .find(|member| member.selected)
        .and_then(|member| member.delay)
        .or_else(|| {
            current
                .as_deref()
                .and_then(|name| by_name.get(name).copied())
                .and_then(|proxy| proxy.delay)
        })
        .or(proxy.delay);
    PanelGroup {
        name: proxy.name.clone(),
        icon,
        current,
        delay: current_delay,
        members,
    }
}

/// Applies the delays of the shared board to the policy groups of the panel.
///
/// A member the board knows gets its fresh delay, including none when the test
/// could not reach it. The delay of the group is the delay of the member it
/// points at. Returns whether anything changed.
pub fn overlay_records(groups: &mut [PanelGroup], records: &[Record]) -> bool {
    let delays: HashMap<&str, Option<u64>> = records
        .iter()
        .map(|record| (record.name.as_str(), record.rtt_ms))
        .collect();
    let mut changed = false;
    for group in groups.iter_mut() {
        for member in &mut group.members {
            if let Some(delay) = delays.get(member.name.as_str()) {
                if member.delay != *delay {
                    member.delay = *delay;
                    changed = true;
                }
            }
            if !member.is_group {
                continue;
            }
            for node in &mut member.nodes {
                if let Some(delay) = delays.get(node.name.as_str()) {
                    if node.delay != *delay {
                        node.delay = *delay;
                        changed = true;
                    }
                }
            }
            if !delays.contains_key(member.name.as_str()) {
                // The exit group has no fresh result of its own: follow the
                // node it points at when the board tested that node.
                let delay = member
                    .current
                    .as_deref()
                    .and_then(|name| member.nodes.iter().find(|node| node.name == name))
                    .map(|node| node.delay);
                if let Some(delay) = delay {
                    if member.delay != delay {
                        member.delay = delay;
                        changed = true;
                    }
                }
            }
        }
        if let Some(current) = group.members.iter().find(|member| member.selected) {
            if group.delay != current.delay {
                group.delay = current.delay;
                changed = true;
            }
        } else if let Some(delay) = delays.get(group.name.as_str()) {
            // A group whose selected member is not part of the list keeps the
            // delay that was measured for the group itself.
            if group.delay != *delay {
                group.delay = *delay;
                changed = true;
            }
        }
    }
    changed
}

/// Picks a member in the state at once, before the core is asked again.
///
/// Returns whether the group is there.
pub fn apply_selection(groups: &mut [PanelGroup], group_name: &str, member_name: &str) -> bool {
    if let Some(group) = groups.iter_mut().find(|group| group.name == group_name) {
        let mut delay = None;
        for member in &mut group.members {
            member.selected = member.name == member_name;
            if member.selected {
                delay = member.delay;
            }
        }
        group.current = Some(member_name.to_string());
        group.delay = delay;
        return true;
    }
    // A nested exit group: the node it points at changes, and the group that
    // points at it follows when it is the picked member.
    let mut found = false;
    for group in groups.iter_mut() {
        let mut touched = false;
        for member in &mut group.members {
            if member.is_group && member.name == group_name {
                if let Some(node) = member.nodes.iter().find(|node| node.name == member_name) {
                    member.current = Some(member_name.to_string());
                    member.delay = node.delay;
                    touched = true;
                    found = true;
                }
            }
        }
        if touched {
            if let Some(selected) = group.members.iter().find(|member| member.selected) {
                group.delay = selected.delay;
            }
        }
    }
    found
}

/// The delay as the panel writes it.
pub fn delay_label(delay: Option<u64>) -> String {
    match delay {
        Some(ms) => format!("{ms} ms"),
        None => "—".to_string(),
    }
}

/// The answer of the background read of the groups.
struct Loaded {
    groups: Vec<PanelGroup>,
}

/// The stamp of a file, used to forget the cached metadata when it changes.
#[derive(Clone, PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
}

/// The metadata read from the database, with the stamp it came from.
struct CachedMeta {
    path: PathBuf,
    stamp: FileStamp,
    meta: Vec<GroupMeta>,
}

static META_CACHE: Mutex<Option<CachedMeta>> = Mutex::new(None);

/// The stamp of a file, when it is there.
fn file_stamp(path: &Path) -> Option<FileStamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(FileStamp {
        modified: metadata.modified().ok(),
        len: metadata.len(),
    })
}

/// Reads the order and icons of the policy groups from the database.
fn database_meta() -> Result<Vec<GroupMeta>, String> {
    let path = default_database_path()?;
    let stamp = file_stamp(&path);
    if let Some(stamp) = stamp {
        let cache = META_CACHE.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(cached) = cache.as_ref() {
            if cached.path == path && cached.stamp == stamp {
                return Ok(cached.meta.clone());
            }
        }
    }
    let headers = policy_groups::store::load_headers(&path)?;
    let meta = order_headers(&headers);
    if let Some(stamp) = file_stamp(&path) {
        let mut cache = META_CACHE.lock().unwrap_or_else(|error| error.into_inner());
        *cache = Some(CachedMeta {
            path,
            stamp,
            meta: meta.clone(),
        });
    }
    Ok(meta)
}

/// Reads the fallback metadata out of the runtime configuration.
fn runtime_meta_from_path(path: &Path) -> Vec<GroupMeta> {
    std::fs::read_to_string(path)
        .map(|yaml| runtime_meta(&yaml))
        .unwrap_or_default()
}

/// The metadata of the policy groups, falling back to the runtime when the
/// database is not there or holds no groups.
fn load_meta(runtime_path: &Path) -> Vec<GroupMeta> {
    match database_meta() {
        Ok(meta) if !meta.is_empty() => return meta,
        Ok(_) => {}
        Err(error) => crate::features::logging::warn(
            "panel",
            &format!("读取策略组顺序失败，回退运行配置：{error}"),
        ),
    }
    runtime_meta_from_path(runtime_path)
}

/// The reason a controller request failed, as the panel writes it.
fn read_error(error: &DelayError) -> String {
    if matches!(error, DelayError::CoreNotRunning) {
        "内核未启动，无法读取策略组".to_string()
    } else {
        format!("读取策略组失败：{}", error.message())
    }
}

/// Reads the policy groups of the running core. Blocking; called on a thread.
fn load_path(path: &Path) -> Result<Loaded, String> {
    let meta = load_meta(path);
    let controller = mihomo_controller::read_controller(path)?;
    let proxies =
        mihomo_controller::fetch_proxies(&controller).map_err(|error| read_error(&error))?;
    let mut groups = build_groups(&proxies, &meta);
    // The board holds the results measured through the delay interface, by the
    // panel or by the main window; they are newer than the core's history.
    overlay_records(&mut groups, &board::snapshot());
    Ok(Loaded { groups })
}

/// Tests every member of one group through the core's group interface.
/// Blocking; called on a thread.
fn test_path(
    path: &Path,
    group: &str,
    test_url: &str,
    timeout_ms: u64,
) -> Result<std::collections::BTreeMap<String, u64>, String> {
    let controller = mihomo_controller::read_controller(path)?;
    mihomo_controller::test_group_delay(&controller, group, test_url, timeout_ms).map_err(|error| {
        if matches!(error, DelayError::CoreNotRunning) {
            "内核未启动，无法测速".to_string()
        } else {
            format!("测速失败：{}", error.message())
        }
    })
}

/// Overlays the shared board on the policy groups of the panel.
///
/// Called when a result arrives from the main window; the groups are kept even
/// while the panel is closed, so opening it shows the shared result.
pub fn apply_board(cx: &mut App) {
    let records = board::snapshot();
    if records.is_empty() {
        return;
    }
    let changed = {
        let state = cx.default_global::<PanelGroupsState>();
        if state.groups.is_empty() {
            false
        } else {
            let groups: &mut Vec<PanelGroup> = Arc::make_mut(&mut state.groups);
            overlay_records(groups, &records)
        }
    };
    if changed {
        crate::features::panel::notify(cx);
    }
}

/// Takes the results the main window measured into the shared board and the
/// panel.
pub fn accept_records(cx: &mut App, records: Vec<Record>) {
    let accepted = board::merge(records);
    if accepted.is_empty() {
        return;
    }
    apply_board(cx);
}

/// The records of one group test: the members that answered get their delay,
/// the others are recorded as unreachable.
pub fn group_records(
    members: &[String],
    delays: &std::collections::BTreeMap<String, u64>,
    via: &str,
) -> Vec<Record> {
    members
        .iter()
        .map(|name| match delays.get(name) {
            Some(delay) => Record::measured(name.clone(), *delay, via),
            None => Record::failed(name.clone(), "节点不可达"),
        })
        .collect()
}

/// The record of a tested group itself, taken from the member it points at.
///
/// The groups that point at this one (for instance a policy group whose
/// selected member is the default group) then show the same delay when the
/// board is put over them.
pub fn group_own_record(
    group: &str,
    current: Option<&str>,
    delays: &std::collections::BTreeMap<String, u64>,
    via: &str,
) -> Option<Record> {
    let current = current?;
    Some(match delays.get(current) {
        Some(delay) => Record::measured(group.to_string(), *delay, via),
        None => Record::failed(group.to_string(), "节点不可达"),
    })
}

/// Clears the expanded group when the group list no longer holds it.
fn keep_expanded(state: &mut PanelGroupsState) {
    let keep = state
        .expanded
        .as_ref()
        .is_some_and(|name| state.groups.iter().any(|group| group.name == *name));
    if !keep {
        state.expanded = None;
    }
}

/// Opens the policy groups of the panel: the list is shown again and read in
/// the background.
pub fn open(cx: &mut App) {
    let urls = {
        let state = cx.default_global::<PanelGroupsState>();
        state.expanded = None;
        state.error = None;
        state
            .groups
            .iter()
            .filter_map(|group| group.icon.clone())
            .collect::<Vec<_>>()
    };
    if !urls.is_empty() {
        group_icons::prefetch(cx, urls);
    }
    refresh(cx);
}

/// Closes the members of a group and shows the list.
pub fn back(cx: &mut App) {
    {
        let state = cx.default_global::<PanelGroupsState>();
        state.expanded = None;
        state.error = None;
    }
    crate::features::panel::notify(cx);
}

/// Shows the members of one group.
pub fn expand(cx: &mut App, group: String) {
    {
        let state = cx.default_global::<PanelGroupsState>();
        state.expanded = Some(group);
        state.error = None;
    }
    crate::features::panel::notify(cx);
}

/// Reads the policy groups of the running core again.
pub fn refresh(cx: &mut App) {
    start_refresh(cx, false);
}

/// Starts reading the policy groups. A forced start supersedes a read that is
/// still on its way.
fn start_refresh(cx: &mut App, force: bool) {
    let Ok(path) = core_manager::runtime_config_path() else {
        {
            let state = cx.default_global::<PanelGroupsState>();
            state.loading = false;
            state.loaded = true;
            state.error = Some("找不到内核的运行配置".to_string());
        }
        crate::features::panel::notify(cx);
        return;
    };
    let seq = {
        let state = cx.default_global::<PanelGroupsState>();
        if state.loading && !force {
            return;
        }
        state.loading = true;
        state.error = None;
        state.seq = state.seq.wrapping_add(1);
        state.seq
    };
    crate::features::panel::notify(cx);
    let (tx, rx) = futures::channel::oneshot::channel::<Result<Loaded, String>>();
    std::thread::spawn(move || {
        let _ = tx.send(load_path(&path));
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("读取策略组没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let mut urls: Option<Vec<String>> = None;
            let applied = {
                let state = cx.default_global::<PanelGroupsState>();
                if state.seq != seq {
                    // A late answer of an older read is dropped as a whole.
                    false
                } else {
                    state.loading = false;
                    state.loaded = true;
                    match outcome {
                        Ok(loaded) => {
                            let loaded_urls = loaded
                                .groups
                                .iter()
                                .filter_map(|group| group.icon.clone())
                                .collect();
                            state.groups = Arc::new(loaded.groups);
                            state.error = None;
                            keep_expanded(state);
                            urls = Some(loaded_urls);
                        }
                        Err(error) => {
                            state.error = Some(error);
                        }
                    }
                    true
                }
            };
            if let Some(urls) = urls {
                if !urls.is_empty() {
                    group_icons::prefetch(cx, urls);
                }
            }
            if applied {
                crate::features::panel::notify(cx);
            }
        });
    })
    .detach();
}

/// The group a test is for: its name, its members and the member it points
/// at.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TestTarget {
    name: String,
    members: Vec<String>,
    current: Option<String>,
}

/// Finds the group to test by its name: a policy group of the list first, then
/// an exit group held by one of the members of a policy group.
fn find_test_target(groups: &[PanelGroup], name: &str) -> Option<TestTarget> {
    if let Some(group) = groups.iter().find(|group| group.name == name) {
        return Some(TestTarget {
            name: group.name.clone(),
            members: group
                .members
                .iter()
                .map(|member| member.name.clone())
                .collect(),
            current: group.current.clone(),
        });
    }
    groups.iter().find_map(|group| {
        group
            .members
            .iter()
            .find(|member| member.is_group && member.name == name)
            .map(|member| TestTarget {
                name: member.name.clone(),
                members: member.nodes.iter().map(|node| node.name.clone()).collect(),
                current: member.current.clone(),
            })
    })
}

/// The member a policy group points at, with the current node of the exit
/// group when the member is one.
pub fn group_current_label(group: &PanelGroup) -> String {
    let Some(current) = group.current.as_deref() else {
        return "未选择".to_string();
    };
    let node = group
        .members
        .iter()
        .find(|member| member.selected && member.is_group)
        .and_then(|member| member.current.as_deref());
    match node {
        Some(node) => format!("{current} · {node}"),
        None => current.to_string(),
    }
}

/// Tests every member of one policy group through the core's group interface.
pub fn test_group(cx: &mut App, group: String) {
    test_named(cx, group);
}

/// Tests every node of one exit group through the core's group interface.
pub fn test_exit(cx: &mut App, exit: String) {
    test_named(cx, exit);
}

/// Tests one group by name: a policy group of the list or an exit group held
/// by one of its members.
fn test_named(cx: &mut App, group: String) {
    let test_url = ApplicationSettings::speed_test_url(cx);
    let timeout_ms = ApplicationSettings::speed_test_timeout(cx);
    let Ok(path) = core_manager::runtime_config_path() else {
        {
            let state = cx.default_global::<PanelGroupsState>();
            state.error = Some("找不到内核的运行配置".to_string());
        }
        crate::features::panel::notify(cx);
        return;
    };
    let target = {
        let state = cx.default_global::<PanelGroupsState>();
        if state.testing.iter().any(|name| name == &group) {
            return;
        }
        find_test_target(&state.groups, &group)
    };
    let Some(target) = target else {
        {
            let state = cx.default_global::<PanelGroupsState>();
            state.error = Some(format!("找不到要测速的分组：{group}"));
        }
        crate::features::panel::notify(cx);
        return;
    };
    let (members, current) = {
        let state = cx.default_global::<PanelGroupsState>();
        state.testing.push(target.name.clone());
        state.loading = false;
        state.error = None;
        (target.members, target.current)
    };
    crate::features::panel::notify(cx);
    let (tx, rx) = futures::channel::oneshot::channel::<
        Result<std::collections::BTreeMap<String, u64>, String>,
    >();
    let thread_group = group.clone();
    let thread_url = test_url.clone();
    std::thread::spawn(move || {
        let _ = tx.send(test_path(&path, &thread_group, &thread_url, timeout_ms));
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("测速没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let mut published = Vec::new();
            {
                let state = cx.default_global::<PanelGroupsState>();
                state.testing.retain(|name| name != &group);
                match outcome {
                    Ok(delays) => {
                        let via = format!("经 mihomo 测速（{test_url}，超时 {timeout_ms} ms）");
                        let mut records = group_records(&members, &delays, &via);
                        if let Some(record) =
                            group_own_record(&group, current.as_deref(), &delays, &via)
                        {
                            records.push(record);
                        }
                        published = board::publish(records);
                        state.loaded = true;
                        state.error = None;
                        keep_expanded(state);
                    }
                    Err(error) => {
                        crate::features::logging::warn("panel", &error);
                        state.error = Some(error);
                    }
                }
            }
            if !published.is_empty() {
                // The main window shows the same results: hand them over the
                // pipe, and put them over the panel's groups.
                crate::window_process::send_latency(cx, &published);
                apply_board(cx);
            }
            crate::features::panel::notify(cx);
        });
    })
    .detach();
}

/// Tells the core that a group should use another member, then tells the
/// rest of the program that the way out changed.
pub fn select_member(cx: &mut App, group: String, member: String) {
    let Ok(path) = core_manager::runtime_config_path() else {
        {
            let state = cx.default_global::<PanelGroupsState>();
            state.error = Some("找不到内核的运行配置".to_string());
        }
        crate::features::panel::notify(cx);
        return;
    };
    let close_connections = ApplicationSettings::close_connections_on_policy_change(cx);
    {
        let state = cx.default_global::<PanelGroupsState>();
        if state.selecting.is_some() {
            return;
        }
        state.selecting = Some(PanelSelecting {
            group: group.clone(),
            member: member.clone(),
        });
        state.error = None;
    }
    crate::features::panel::notify(cx);
    let (tx, rx) = futures::channel::oneshot::channel::<Result<(), String>>();
    let thread_group = group.clone();
    let thread_member = member.clone();
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let controller = mihomo_controller::read_controller(&path)?;
            mihomo_controller::select_member(&controller, &thread_group, &thread_member)?;
            if close_connections {
                if let Err(error) = mihomo_controller::close_all_connections(&controller) {
                    crate::features::logging::warn(
                        "panel",
                        &format!("面板切换策略后断开连接失败：{error}"),
                    );
                }
            }
            Ok(())
        })();
        let _ = tx.send(result);
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("切换出口没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let picked = {
                let state = cx.default_global::<PanelGroupsState>();
                state.selecting = None;
                match outcome {
                    Ok(()) => {
                        state.error = None;
                        let groups: &mut Vec<PanelGroup> = Arc::make_mut(&mut state.groups);
                        apply_selection(groups, &group, &member);
                        true
                    }
                    Err(reason) => {
                        let message = format!("切换出口失败：{reason}");
                        crate::features::logging::warn("panel", &message);
                        state.error = Some(message);
                        false
                    }
                }
            };
            if picked {
                crate::features::logging::info(
                    "panel",
                    &format!("面板把策略组 {group} 切换为 {member}"),
                );
                // The machine goes out by another member now, so the report
                // of the address is read again when that is worth a read.
                crate::features::ipok::auto_refresh(cx);
                // The group may point at another member already; read the
                // groups once more so every marked member is right.
                start_refresh(cx, true);
            } else {
                crate::features::panel::notify(cx);
            }
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(name: &str, icon: Option<&str>) -> GroupMeta {
        GroupMeta {
            name: name.to_string(),
            icon: icon.map(str::to_string),
        }
    }

    fn header(id: &str, name: &str, icon: Option<&str>) -> PolicyGroupHeader {
        PolicyGroupHeader {
            id: id.to_string(),
            name: name.to_string(),
            icon: icon.map(str::to_string),
        }
    }

    fn selector(name: &str, now: Option<&str>, members: &[&str]) -> CoreProxy {
        CoreProxy {
            name: name.to_string(),
            kind: "Selector".to_string(),
            now: now.map(str::to_string),
            all: members.iter().map(|name| name.to_string()).collect(),
            ..Default::default()
        }
    }

    fn node(name: &str, kind: &str, delay: Option<u64>) -> CoreProxy {
        CoreProxy {
            name: name.to_string(),
            kind: kind.to_string(),
            delay,
            ..Default::default()
        }
    }

    #[test]
    fn the_runtime_meta_keeps_selectors_and_their_icons() {
        let yaml = concat!(
            "proxies:\n  - name: n\n",
            "proxy-groups:\n",
            "  - name: 香港\n    type: url-test\n",
            "  - name: GLOBAL\n    type: select\n",
            "  - name: 普通BGP\n    type: select\n    icon: https://example.com/bgp.png\n",
            "rules:\n  - MATCH,普通BGP\n",
        );
        assert_eq!(
            runtime_meta(yaml),
            vec![meta("普通BGP", Some("https://example.com/bgp.png"))]
        );
    }

    #[test]
    fn a_runtime_that_cannot_be_read_has_no_order() {
        assert!(runtime_meta("proxy-groups: [").is_empty());
        assert!(runtime_meta("mode: rule").is_empty());
    }

    #[test]
    fn the_stored_headers_are_ordered_like_the_main_window() {
        let headers = vec![
            header(
                crate::features::node_groups::FALLBACK_EXIT_ID,
                "漏网之鱼",
                Some("https://example.com/fallback.png"),
            ),
            header(
                policy_groups::DEFAULT_GROUP_ID,
                "默认节点",
                Some("https://example.com/default.png"),
            ),
            header("ai", "AI", Some("https://example.com/ai.png")),
            header("media", "媒体", None),
        ];
        assert_eq!(
            order_headers(&headers),
            vec![
                meta("默认节点", Some("https://example.com/default.png")),
                meta("AI", Some("https://example.com/ai.png")),
                meta("媒体", None),
                meta("漏网之鱼", Some("https://example.com/fallback.png")),
            ]
        );
    }

    #[test]
    fn only_selectors_of_the_main_window_are_kept_in_its_order_with_icons() {
        let hk = CoreProxy {
            name: "香港".to_string(),
            kind: "URLTest".to_string(),
            now: Some("n1".to_string()),
            all: vec!["n1".to_string()],
            delay: Some(88),
            ..Default::default()
        };
        let global = selector("GLOBAL", Some("普通BGP"), &["普通BGP"]);
        let exit_group = selector("出口分组", Some("香港"), &["香港"]);
        let bgp = selector("普通BGP", Some("香港"), &["香港", "直连"]);
        let ai = selector("AI", Some("直连"), &["直连"]);
        let unknown = selector("未知组", None, &["直连"]);
        let empty = selector("空组", None, &[]);
        let direct = node("直连", "Direct", None);
        let proxies = vec![hk, global, exit_group, bgp, ai, unknown, empty, direct];
        let meta = vec![
            meta("普通BGP", Some("https://example.com/bgp.png")),
            meta("AI", Some("https://example.com/ai.png")),
            meta("空组", None),
        ];
        let groups = build_groups(&proxies, &meta);
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(names, vec!["普通BGP", "AI"]);
        assert_eq!(
            groups[0].icon.as_deref(),
            Some("https://example.com/bgp.png")
        );
        assert_eq!(
            groups[1].icon.as_deref(),
            Some("https://example.com/ai.png")
        );
        let bgp = &groups[0];
        assert_eq!(bgp.current.as_deref(), Some("香港"));
        assert_eq!(bgp.delay, Some(88));
        assert_eq!(bgp.members.len(), 2);
        assert_eq!(bgp.members[0].name, "香港");
        assert_eq!(bgp.members[0].delay, Some(88));
        assert!(bgp.members[0].selected);
        assert_eq!(bgp.members[1].name, "直连");
        assert_eq!(bgp.members[1].delay, None);
        assert!(!bgp.members[1].selected);
        assert_eq!(groups[1].current.as_deref(), Some("直连"));
    }

    #[test]
    fn a_group_without_an_entry_in_the_main_window_is_left_out() {
        let exit_group = selector("出口分组", Some("直连"), &["直连"]);
        let direct = node("直连", "Direct", None);
        let groups = build_groups(&[exit_group, direct], &[]);
        assert!(groups.is_empty());
    }

    #[test]
    fn a_selection_updates_the_group_before_the_core_is_asked_again() {
        let bgp = selector("普通BGP", Some("香港"), &["香港", "直连"]);
        let hk = node("香港", "URLTest", Some(88));
        let direct = node("直连", "Direct", None);
        let mut groups = build_groups(&[bgp, hk, direct], &[meta("普通BGP", None)]);
        assert!(apply_selection(&mut groups, "普通BGP", "直连"));
        assert_eq!(groups[0].current.as_deref(), Some("直连"));
        assert_eq!(groups[0].delay, None);
        assert!(!groups[0].members[0].selected);
        assert!(groups[0].members[1].selected);
        assert!(!apply_selection(&mut groups, "没有这个组", "直连"));
    }

    #[test]
    fn the_delays_of_the_shared_board_are_put_over_the_members() {
        let bgp = selector("普通BGP", Some("香港"), &["香港", "直连"]);
        let hk = node("香港", "URLTest", Some(88));
        let direct = node("直连", "Direct", Some(70));
        let mut groups = build_groups(&[bgp, hk, direct], &[meta("普通BGP", None)]);
        let records = vec![
            Record::measured("香港", 42, "经 mihomo 测速"),
            Record::failed("直连", "节点不可达"),
        ];
        assert!(overlay_records(&mut groups, &records));
        assert_eq!(groups[0].members[0].delay, Some(42));
        assert_eq!(groups[0].members[1].delay, None);
        assert_eq!(groups[0].delay, Some(42));
        // The same board again changes nothing.
        assert!(!overlay_records(&mut groups, &records));
    }

    #[test]
    fn a_group_test_records_missing_members_as_unreachable() {
        let members = vec!["香港".to_string(), "直连".to_string()];
        let mut delays = std::collections::BTreeMap::new();
        delays.insert("香港".to_string(), 66);
        let records = group_records(&members, &delays, "经 mihomo 测速");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].name, "香港");
        assert_eq!(records[0].rtt_ms, Some(66));
        assert_eq!(records[1].name, "直连");
        assert_eq!(records[1].rtt_ms, None);
        assert_eq!(records[1].reason, "节点不可达");
    }

    #[test]
    fn a_tested_group_is_shared_with_the_groups_that_point_at_it() {
        let default_group = selector("默认节点", Some("香港"), &["香港", "台湾"]);
        let media = selector("华语媒体", Some("默认节点"), &["默认节点", "香港"]);
        let hk = node("香港", "URLTest", None);
        let tw = node("台湾", "URLTest", None);
        let mut groups = build_groups(
            &[default_group, media, hk, tw],
            &[meta("默认节点", None), meta("华语媒体", None)],
        );
        let members = vec!["香港".to_string(), "台湾".to_string()];
        let mut delays = std::collections::BTreeMap::new();
        delays.insert("香港".to_string(), 52);
        let mut records = group_records(&members, &delays, "经 mihomo 测速");
        records
            .push(group_own_record("默认节点", Some("香港"), &delays, "经 mihomo 测速").unwrap());
        assert!(overlay_records(&mut groups, &records));
        assert_eq!(groups[0].delay, Some(52));
        assert_eq!(groups[1].delay, Some(52));
        assert_eq!(groups[1].members[0].name, "默认节点");
        assert_eq!(groups[1].members[0].delay, Some(52));
        // A group whose selected member did not answer is recorded as unreachable.
        let failed = group_own_record("默认节点", Some("台湾"), &delays, "经 mihomo 测速").unwrap();
        assert_eq!(failed.name, "默认节点");
        assert_eq!(failed.rtt_ms, None);
        assert!(group_own_record("默认节点", None, &delays, "v").is_none());
    }

    #[test]
    fn the_delay_is_written_with_its_unit_or_a_dash() {
        assert_eq!(delay_label(Some(88)), "88 ms");
        assert_eq!(delay_label(None), "—");
    }

    fn url_test(name: &str, now: Option<&str>, fixed: Option<&str>, nodes: &[&str]) -> CoreProxy {
        CoreProxy {
            name: name.to_string(),
            kind: "URLTest".to_string(),
            now: now.map(str::to_string),
            fixed: fixed.map(str::to_string),
            all: nodes.iter().map(|name| name.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn exit_groups_show_their_current_node_and_nodes() {
        let default = selector("默认节点", Some("香港"), &["香港", "直连"]);
        let hk = url_test("香港", Some("n1"), None, &["n1", "n2"]);
        let n1 = node("n1", "Vless", Some(40));
        let n2 = node("n2", "Vless", Some(60));
        let direct = node("直连", "Direct", None);
        let groups = build_groups(&[default, hk, n1, n2, direct], &[meta("默认节点", None)]);
        let parent = &groups[0];
        assert_eq!(parent.current.as_deref(), Some("香港"));
        let hk_member = &parent.members[0];
        assert!(hk_member.is_group);
        assert!(hk_member.selected);
        assert_eq!(hk_member.current.as_deref(), Some("n1"));
        assert_eq!(hk_member.delay, Some(40));
        assert_eq!(hk_member.nodes.len(), 2);
        assert_eq!(hk_member.nodes[0].name, "n1");
        assert_eq!(hk_member.nodes[0].delay, Some(40));
        assert_eq!(hk_member.nodes[1].name, "n2");
        assert_eq!(hk_member.nodes[1].delay, Some(60));
        assert!(!parent.members[1].is_group);
        assert!(parent.members[1].current.is_none());
        assert!(parent.members[1].nodes.is_empty());
        assert_eq!(group_current_label(parent), "香港 · n1");
    }

    #[test]
    fn a_fixed_exit_group_points_at_its_fixed_node() {
        let default = selector("默认节点", Some("香港"), &["香港"]);
        let hk = url_test("香港", Some("n1"), Some("n2"), &["n1", "n2"]);
        let n1 = node("n1", "Vless", Some(40));
        let n2 = node("n2", "Vless", Some(60));
        let groups = build_groups(&[default, hk, n1, n2], &[meta("默认节点", None)]);
        let hk_member = &groups[0].members[0];
        assert_eq!(hk_member.current.as_deref(), Some("n2"));
        assert_eq!(hk_member.delay, Some(60));
        assert_eq!(groups[0].delay, Some(60));
    }

    #[test]
    fn a_selection_inside_an_exit_group_updates_its_current_node() {
        let default = selector("默认节点", Some("香港"), &["香港"]);
        let hk = url_test("香港", Some("n1"), None, &["n1", "n2"]);
        let n1 = node("n1", "Vless", Some(40));
        let n2 = node("n2", "Vless", Some(66));
        let mut groups = build_groups(&[default, hk, n1, n2], &[meta("默认节点", None)]);
        assert_eq!(groups[0].delay, Some(40));
        assert!(apply_selection(&mut groups, "香港", "n2"));
        assert_eq!(groups[0].members[0].current.as_deref(), Some("n2"));
        assert_eq!(groups[0].members[0].delay, Some(66));
        assert_eq!(groups[0].delay, Some(66));
        assert!(!apply_selection(&mut groups, "香港", "missing"));
        assert_eq!(groups[0].members[0].current.as_deref(), Some("n2"));
    }

    #[test]
    fn the_delays_of_the_board_reach_the_nodes_of_an_exit_group() {
        let default = selector("默认节点", Some("香港"), &["香港"]);
        let hk = url_test("香港", Some("n1"), None, &["n1", "n2"]);
        let n1 = node("n1", "Vless", Some(40));
        let n2 = node("n2", "Vless", Some(60));
        let mut groups = build_groups(&[default, hk, n1, n2], &[meta("默认节点", None)]);
        let records = vec![
            Record::measured("n1", 35, "经 mihomo 测速"),
            Record::failed("n2", "节点不可达"),
        ];
        assert!(overlay_records(&mut groups, &records));
        let hk_member = &groups[0].members[0];
        assert_eq!(hk_member.nodes[0].delay, Some(35));
        assert_eq!(hk_member.nodes[1].delay, None);
        // Without a record of the exit group itself its delay follows the
        // current node.
        assert_eq!(hk_member.delay, Some(35));
        assert_eq!(groups[0].delay, Some(35));
        let records = vec![Record::measured("香港", 48, "经 mihomo 测速")];
        assert!(overlay_records(&mut groups, &records));
        assert_eq!(groups[0].members[0].delay, Some(48));
        assert_eq!(groups[0].delay, Some(48));
        assert!(!overlay_records(&mut groups, &records));
    }

    #[test]
    fn a_test_target_can_be_an_exit_group_held_by_a_policy_group() {
        let default = selector("默认节点", Some("香港"), &["香港", "直连"]);
        let hk = url_test("香港", Some("n1"), None, &["n1", "n2"]);
        let n1 = node("n1", "Vless", Some(40));
        let n2 = node("n2", "Vless", Some(60));
        let direct = node("直连", "Direct", None);
        let groups = build_groups(&[default, hk, n1, n2, direct], &[meta("默认节点", None)]);
        let exit = find_test_target(&groups, "香港").expect("the exit group");
        assert_eq!(exit.name, "香港");
        assert_eq!(exit.members, vec!["n1".to_string(), "n2".to_string()]);
        assert_eq!(exit.current.as_deref(), Some("n1"));
        let top = find_test_target(&groups, "默认节点").expect("the policy group");
        assert_eq!(top.members, vec!["香港".to_string(), "直连".to_string()]);
        assert_eq!(top.current.as_deref(), Some("香港"));
        assert!(find_test_target(&groups, "missing").is_none());
        assert_eq!(group_current_label(&groups[0]), "香港 · n1");
        let direct_only = selector("直连组", Some("直连"), &["直连"]);
        let direct = node("直连", "Direct", None);
        let groups = build_groups(&[direct_only, direct], &[meta("直连组", None)]);
        assert_eq!(group_current_label(&groups[0]), "直连");
        let none = selector("无当前", None, &["直连"]);
        let direct = node("直连", "Direct", None);
        let groups = build_groups(&[none, direct], &[meta("无当前", None)]);
        assert_eq!(group_current_label(&groups[0]), "未选择");
    }
}
