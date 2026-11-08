//! Which subscriptions the automatic update touches.
//!
//! Two switches decide it. The program-wide one says whether subscriptions
//! are updated at all; the one every subscription carries says whether it
//! takes part in that. A subscription that has turned its own switch off is
//! left out, even while the program-wide switch is on.
//!
//! The rules are pure functions, so they can be tested without a program, a
//! database or a network.

use std::collections::HashMap;
use std::time::Duration;

use super::model::Subscription;

/// Whether the subscription takes part in the automatic update.
///
/// A subscription that is turned off is not updated at all, and a subscription
/// that has turned the automatic update off for itself does not follow the
/// program-wide switch.
pub fn takes_part(subscription: &Subscription) -> bool {
    subscription.enabled && subscription.auto_update
}

/// Whether the interval has passed since the subscription was last tried.
pub fn is_due(last_tried: u64, now: u64, interval: Duration) -> bool {
    now.saturating_sub(last_tried) >= interval.as_secs()
}

/// The ids of the subscriptions that are to be updated now.
///
/// `attempts` says when each subscription was last tried by the automatic
/// update. The time of the last update of the subscription itself counts as
/// well, so a subscription that was updated by hand is not fetched again right
/// away, and one whose update failed waits for another interval instead of
/// being tried on every check.
pub fn due_subscription_ids(
    program_wide: bool,
    subscriptions: &[Subscription],
    attempts: &HashMap<String, u64>,
    now: u64,
    interval: Duration,
) -> Vec<String> {
    // The program-wide switch is the master: with it off nothing is updated.
    if !program_wide {
        return Vec::new();
    }
    subscriptions
        .iter()
        .filter(|subscription| takes_part(subscription))
        .filter(|subscription| {
            let last_tried = subscription
                .updated_at
                .max(attempts.get(&subscription.id).copied().unwrap_or(0));
            is_due(last_tried, now, interval)
        })
        .map(|subscription| subscription.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::subscription_manager::model::SubscriptionUsage;

    fn subscription(id: &str, enabled: bool, auto_update: bool, updated_at: u64) -> Subscription {
        Subscription {
            id: id.to_string(),
            name: id.to_string(),
            url: format!("https://example.com/{id}"),
            user_agent: "clash.mate".to_string(),
            enabled,
            auto_update,
            file_name: format!("{id}.yaml"),
            usage: SubscriptionUsage::default(),
            updated_at,
            created_at: updated_at,
            name_prefix: String::new(),
            last_error: None,
            node_count: 0,
        }
    }

    const HOUR: Duration = Duration::from_secs(3600);

    #[test]
    fn the_program_wide_switch_updates_nothing_when_it_is_off() {
        let subscriptions = vec![subscription("a", true, true, 0)];
        let ids = due_subscription_ids(false, &subscriptions, &HashMap::new(), 100 * 3600, HOUR);
        assert!(ids.is_empty(), "{ids:?}");
    }

    #[test]
    fn a_subscription_that_turned_the_update_off_is_left_out() {
        let subscriptions = vec![
            subscription("a", true, false, 0),
            subscription("b", true, true, 0),
        ];
        let ids = due_subscription_ids(true, &subscriptions, &HashMap::new(), 100 * 3600, HOUR);
        assert_eq!(ids, vec!["b".to_string()]);
    }

    #[test]
    fn a_turned_off_subscription_is_not_updated() {
        let subscriptions = vec![subscription("a", false, true, 0)];
        let ids = due_subscription_ids(true, &subscriptions, &HashMap::new(), 100 * 3600, HOUR);
        assert!(ids.is_empty(), "{ids:?}");
    }

    #[test]
    fn a_subscription_updated_recently_is_not_due() {
        let subscriptions = vec![subscription("a", true, true, 100 * 3600 - 60)];
        let ids = due_subscription_ids(true, &subscriptions, &HashMap::new(), 100 * 3600, HOUR);
        assert!(ids.is_empty(), "{ids:?}");
    }

    #[test]
    fn a_subscription_updated_long_ago_is_due() {
        let subscriptions = vec![subscription("a", true, true, 100 * 3600 - HOUR.as_secs())];
        let ids = due_subscription_ids(true, &subscriptions, &HashMap::new(), 100 * 3600, HOUR);
        assert_eq!(ids, vec!["a".to_string()]);
    }

    #[test]
    fn a_failed_update_waits_for_another_interval() {
        // The subscription was updated long ago, but the automatic update has
        // just tried it and failed.
        let subscriptions = vec![subscription("a", true, true, 0)];
        let mut attempts = HashMap::new();
        attempts.insert("a".to_string(), 100 * 3600 - 60);
        let ids = due_subscription_ids(true, &subscriptions, &attempts, 100 * 3600, HOUR);
        assert!(ids.is_empty(), "{ids:?}");
    }

    #[test]
    fn an_update_by_hand_pushes_the_next_try_back() {
        // The automatic update tried it, but the subscription was updated by
        // hand afterwards, so it is not due yet.
        let subscriptions = vec![subscription("a", true, true, 100 * 3600 - 60)];
        let mut attempts = HashMap::new();
        attempts.insert("a".to_string(), 100 * 3600 - 3600);
        let ids = due_subscription_ids(true, &subscriptions, &attempts, 100 * 3600, HOUR);
        assert!(ids.is_empty(), "{ids:?}");
    }
}
