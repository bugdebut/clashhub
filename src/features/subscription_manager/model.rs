#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubscriptionUsage {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<u64>,
}

impl SubscriptionUsage {
    pub fn percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            ((self.upload.saturating_add(self.download) as f64 / self.total as f64) * 100.0)
                .clamp(0.0, 100.0) as f32
        }
    }

    pub fn expiring_soon(&self, now: u64) -> bool {
        self.expire
            .is_some_and(|expire| expire > now && expire.saturating_sub(now) < 7 * 24 * 60 * 60)
    }

    /// Whether the traffic of the subscription is used up.
    ///
    /// A subscription without a quota (`total` is 0) never runs out: the
    /// server did not say there is a quota, so there is nothing to run out of.
    pub fn exhausted(&self) -> bool {
        self.total > 0 && self.upload.saturating_add(self.download) >= self.total
    }

    /// Whether the subscription is over its time.
    pub fn expired(&self, now: u64) -> bool {
        self.expire.is_some_and(|expire| expire <= now)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionPayload {
    pub name: Option<String>,
    pub usage: SubscriptionUsage,
    pub profile_text: String,
    /// Share-link lines that were skipped during conversion; 0 for YAML subscriptions.
    pub skipped: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub user_agent: String,
    pub enabled: bool,
    /// Whether the subscription takes part in the automatic update.
    ///
    /// The program-wide switch decides whether subscriptions are updated at
    /// all; this one decides whether this subscription joins in. A
    /// subscription that has turned it off is not updated, even while the
    /// program-wide switch is on.
    pub auto_update: bool,
    pub file_name: String,
    pub usage: SubscriptionUsage,
    pub updated_at: u64,
    /// When the subscription was added. Stable across updates, unlike `updated_at`.
    pub created_at: u64,
    /// Prefix added to every node name from this subscription in the runtime config.
    /// Empty means no prefix.
    pub name_prefix: String,
    pub last_error: Option<String>,
    /// How many nodes the subscription has in the database.
    pub node_count: u64,
}

impl Subscription {
    /// Whether the nodes of this subscription belong in the runtime
    /// configuration.
    ///
    /// A subscription that is turned off does not bring its nodes along, and
    /// neither does one whose traffic is used up or whose time is over: there
    /// is nothing to connect to any more.
    pub fn takes_part(&self, now: u64) -> bool {
        self.enabled && !self.usage.exhausted() && !self.usage.expired(now)
    }
}

/// A subscription that is being downloaded and is not in the database yet.
///
/// The page shows a card for it right away, so the download does not look like
/// nothing happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingSubscription {
    pub id: String,
    pub url: String,
}

impl PendingSubscription {
    /// The name shown on the card while the subscription is downloaded.
    ///
    /// A web address is shown as its host, a file on this computer as the name
    /// of the file, and anything else as it is.
    pub fn display_name(&self) -> String {
        let url = self.url.trim();
        if let Some(path) = url.strip_prefix(super::download::LOCAL_PREFIX) {
            return path
                .rsplit(['/', '\\'])
                .next()
                .filter(|name| !name.is_empty())
                .unwrap_or(url)
                .to_string();
        }
        if let Some((_, rest)) = url.split_once("://") {
            let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
            // The part before an `@` is the user of the address, not the host.
            let host = host.rsplit('@').next().unwrap_or_default();
            if !host.is_empty() {
                return host.to_string();
            }
        }
        url.to_string()
    }
}

/// Counts the subscriptions that are being downloaded, so every one of them
/// has an id of its own.
static PENDING_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Clone, Debug, Default)]
pub struct SubscriptionListState {
    pub items: Vec<Subscription>,
    /// The subscriptions that are being downloaded, newest first.
    pub pending: Vec<PendingSubscription>,
    pub loading: bool,
    /// The problems of the subscriptions, by the id of the subscription.
    ///
    /// The page shows them on the card of the subscription: an icon, and
    /// hovering over the icon says what the problem is.
    pub problems: std::collections::HashMap<String, String>,
    /// A problem that belongs to no subscription: the database is not there,
    /// the runtime configuration could not be written.
    ///
    /// The page shows it on the head of the page, the same way it shows the
    /// problems of a subscription on its card.
    pub page_problem: Option<String>,
    pub busy_ids: Vec<String>,
    pub edit_target: Option<Subscription>,
    pub edit_dialog_open: bool,
    pub delete_target: Option<Subscription>,
    pub delete_dialog_open: bool,
    /// Whether the dialog for adding a subscription is open.
    pub add_dialog_open: bool,
    /// Where the node page's list comes from: the running core.
    pub node_source: super::nodes::NodeSource,
    /// Subscriptions whose stored YAML could not be read while listing nodes.
    pub node_problems: Vec<String>,
    /// Selected node tab: `None` is the "全部" tab, otherwise a subscription name.
    pub node_tab: Option<String>,
    /// Sort order of the node cards.
    pub node_sort: super::nodes::NodeSort,
    /// Latency of each node by display name. In memory only; cleared on restart.
    pub latency: std::collections::HashMap<String, crate::features::node_latency::Latency>,
    /// What each node can carry (UDP, XUDP), by display name. The core reports
    /// it, so it is empty while the core is not running.
    pub node_caps:
        std::collections::HashMap<String, crate::features::subscription_manager::nodes::NodeCaps>,
    /// A latency test is running; starting another is refused until it finishes.
    pub latency_running: bool,
    /// The latency test of the whole groups is running.
    ///
    /// It is apart from `latency_running` because testing one node is a
    /// different thing from testing the groups, and the button that tests the
    /// groups only waits for the groups.
    pub group_test_running: bool,
    /// Runtime name of the node whose speed test is running, shown as "测试中".
    pub latency_target: Option<String>,
    /// Why the last latency test could not complete, shown on the node page.
    pub latency_error: Option<String>,
    /// Why the last speed-test settings change was refused, shown on the node page.
    pub speed_test_error: Option<String>,
}

impl SubscriptionListState {
    pub fn is_busy(&self, id: &str) -> bool {
        self.busy_ids.iter().any(|busy_id| busy_id == id)
    }

    /// Adds a subscription that is being downloaded and returns its id.
    pub fn begin_pending(&mut self, url: &str) -> String {
        let id = format!(
            "pending-{}",
            PENDING_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        self.pending.insert(
            0,
            PendingSubscription {
                id: id.clone(),
                url: url.to_string(),
            },
        );
        id
    }

    /// Removes the subscription that was being downloaded: it is in the
    /// database now, or it failed.
    pub fn finish_pending(&mut self, id: &str) {
        self.pending.retain(|pending| pending.id != id);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubscriptionSettingsPatch {
    pub name: Option<String>,
    pub url: Option<String>,
    pub user_agent: Option<String>,
    pub enabled: Option<bool>,
    /// `Some(false)` keeps the subscription out of the automatic update.
    pub auto_update: Option<bool>,
    /// `Some("")` clears the prefix; `None` leaves it unchanged.
    pub name_prefix: Option<String>,
}

/// Formats a timestamp as the time that has passed since then.
///
/// A time in the last minute reads "刚刚", then the minutes, the hours and the
/// days that have passed.
pub fn format_relative_time(timestamp: u64, now: u64) -> String {
    let elapsed = now.saturating_sub(timestamp);
    let minutes = elapsed / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    if elapsed < 60 {
        "刚刚".to_string()
    } else if minutes < 60 {
        format!("{minutes} 分钟前")
    } else if hours < 24 {
        format!("{hours} 小时前")
    } else {
        format!("{days} 天前")
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.2} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recent_time_reads_as_just_now() {
        assert_eq!(format_relative_time(100, 100), "刚刚");
        assert_eq!(format_relative_time(100, 159), "刚刚");
    }

    #[test]
    fn minutes_hours_and_days_are_counted() {
        assert_eq!(format_relative_time(0, 60), "1 分钟前");
        assert_eq!(format_relative_time(0, 59 * 60), "59 分钟前");
        assert_eq!(format_relative_time(0, 60 * 60), "1 小时前");
        assert_eq!(format_relative_time(0, 23 * 3600), "23 小时前");
        assert_eq!(format_relative_time(0, 24 * 3600), "1 天前");
        assert_eq!(format_relative_time(0, 3 * 24 * 3600), "3 天前");
    }

    #[test]
    fn a_time_in_the_future_does_not_turn_negative() {
        assert_eq!(format_relative_time(200, 100), "刚刚");
    }

    fn subscription(enabled: bool, usage: SubscriptionUsage) -> Subscription {
        Subscription {
            id: "id".to_string(),
            name: "名字".to_string(),
            url: "https://example.com/config.yaml".to_string(),
            user_agent: "clash.mate".to_string(),
            enabled,
            auto_update: true,
            file_name: "id.yaml".to_string(),
            usage,
            updated_at: 0,
            created_at: 0,
            name_prefix: String::new(),
            last_error: None,
            node_count: 0,
        }
    }

    #[test]
    fn a_subscription_without_a_quota_never_runs_out() {
        let usage = SubscriptionUsage {
            upload: 100,
            download: 100,
            total: 0,
            expire: None,
        };
        assert!(!usage.exhausted());
    }

    #[test]
    fn a_subscription_whose_traffic_is_used_up_is_used_up() {
        let usage = SubscriptionUsage {
            upload: 60,
            download: 40,
            total: 100,
            expire: None,
        };
        assert!(usage.exhausted());
        // A little more traffic than the quota is still used up.
        let usage = SubscriptionUsage {
            upload: 60,
            download: 41,
            total: 100,
            expire: None,
        };
        assert!(usage.exhausted());
    }

    #[test]
    fn a_subscription_is_over_when_its_time_has_passed() {
        let usage = SubscriptionUsage {
            upload: 0,
            download: 0,
            total: 0,
            expire: Some(1000),
        };
        assert!(!usage.expired(999));
        assert!(usage.expired(1000));
        assert!(usage.expired(1001));
    }

    #[test]
    fn a_subscription_that_is_being_downloaded_is_added_and_removed_by_its_id() {
        let mut state = SubscriptionListState::default();
        let first = state.begin_pending("https://a.example.com/sub");
        let second = state.begin_pending("https://b.example.com/sub");
        assert_ne!(first, second);
        assert_eq!(state.pending.len(), 2);
        state.finish_pending(&first);
        assert_eq!(state.pending.len(), 1);
        assert_eq!(state.pending[0].id, second);
        // An id that is not there any more changes nothing.
        state.finish_pending(&first);
        assert_eq!(state.pending.len(), 1);
    }

    #[test]
    fn the_name_of_a_subscription_that_is_being_downloaded_is_the_host_of_its_link() {
        let mut state = SubscriptionListState::default();
        state.begin_pending("https://a.example.com/sub?token=1");
        assert_eq!(state.pending[0].display_name(), "a.example.com");
    }

    #[test]
    fn a_link_that_is_not_a_web_address_is_shown_as_it_is() {
        let mut state = SubscriptionListState::default();
        state.begin_pending("file:///home/u/config.yaml");
        assert_eq!(state.pending[0].display_name(), "config.yaml");
        let id = state.pending[0].id.clone();
        state.finish_pending(&id);
        state.begin_pending("not a link");
        assert_eq!(state.pending[0].display_name(), "not a link");
    }

    #[test]
    fn only_a_subscription_that_is_in_use_brings_its_nodes() {
        let usage = SubscriptionUsage::default();
        assert!(subscription(true, usage.clone()).takes_part(1000));
        // A subscription that is turned off does not.
        assert!(!subscription(false, usage.clone()).takes_part(1000));
        // One whose traffic is used up does not.
        let exhausted = SubscriptionUsage {
            upload: 100,
            download: 100,
            total: 100,
            expire: None,
        };
        assert!(!subscription(true, exhausted).takes_part(1000));
        // One whose time is over does not.
        let expired = SubscriptionUsage {
            upload: 0,
            download: 0,
            total: 0,
            expire: Some(500),
        };
        assert!(!subscription(true, expired).takes_part(1000));
    }
}
