//! Which subscriptions the automatic update touches, and when it runs.
//!
//! Two switches decide who takes part. The program-wide one says whether
//! subscriptions are updated at all; the one every subscription carries says
//! whether it joins in. A subscription that has turned its own switch off is
//! left out, even while the program-wide switch is on.
//!
//! The update is one round for the whole set: the subscriptions that take part
//! are updated together, at one moment, and they share one clock. The time of
//! the last round is remembered in the database, so a round is not timed per
//! subscription and a manual update of one subscription does not push the round
//! back.
//!
//! The rules are pure functions, so they can be tested without a program, a
//! database or a network.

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

/// The ids of the subscriptions that the next round updates.
///
/// The program-wide switch is the master: with it off nothing is updated, so
/// the list is empty.
pub fn round_members(program_wide: bool, subscriptions: &[Subscription]) -> Vec<String> {
    if !program_wide {
        return Vec::new();
    }
    subscriptions
        .iter()
        .filter(|subscription| takes_part(subscription))
        .map(|subscription| subscription.id.clone())
        .collect()
}

/// Whether the next round is to run now.
///
/// `last_ran_at` is when the last round was started, or `None` when no round
/// has run yet — then the round is due right away. The time the last round
/// started is used, not the time it ended, so a slow round does not make the
/// next one run on top of it.
pub fn round_due(
    program_wide: bool,
    last_ran_at: Option<u64>,
    now: u64,
    interval: Duration,
) -> bool {
    if !program_wide {
        return false;
    }
    match last_ran_at {
        // No round has run yet, so this one is due.
        None => true,
        Some(last_ran_at) => now.saturating_sub(last_ran_at) >= interval.as_secs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::subscription_manager::model::SubscriptionUsage;

    fn subscription(id: &str, enabled: bool, auto_update: bool) -> Subscription {
        Subscription {
            id: id.to_string(),
            name: id.to_string(),
            url: format!("https://example.com/{id}"),
            user_agent: "clash.mate".to_string(),
            enabled,
            auto_update,
            file_name: format!("{id}.yaml"),
            usage: SubscriptionUsage::default(),
            updated_at: 0,
            created_at: 0,
            name_prefix: String::new(),
            last_error: None,
            node_count: 0,
        }
    }

    const HOUR: Duration = Duration::from_secs(3600);

    #[test]
    fn the_program_wide_switch_updates_nothing_when_it_is_off() {
        let subscriptions = vec![subscription("a", true, true)];
        assert!(round_members(false, &subscriptions).is_empty());
        assert!(!round_due(false, None, 100 * 3600, HOUR));
    }

    #[test]
    fn a_subscription_that_turned_the_update_off_is_left_out() {
        let subscriptions = vec![
            subscription("a", true, false),
            subscription("b", true, true),
        ];
        assert_eq!(round_members(true, &subscriptions), vec!["b".to_string()]);
    }

    #[test]
    fn a_turned_off_subscription_is_not_updated() {
        let subscriptions = vec![subscription("a", false, true)];
        assert!(round_members(true, &subscriptions).is_empty());
    }

    #[test]
    fn every_subscription_that_takes_part_is_updated_in_the_same_round() {
        let subscriptions = vec![
            subscription("a", true, true),
            subscription("b", true, true),
            subscription("c", true, true),
        ];
        assert_eq!(
            round_members(true, &subscriptions),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
    }

    #[test]
    fn a_round_that_never_ran_is_due_right_away() {
        assert!(round_due(true, None, 100 * 3600, HOUR));
    }

    #[test]
    fn a_round_that_just_ran_is_not_due_yet() {
        assert!(!round_due(true, Some(100 * 3600 - 60), 100 * 3600, HOUR));
    }

    #[test]
    fn a_round_is_due_again_after_the_interval() {
        assert!(round_due(
            true,
            Some(100 * 3600 - HOUR.as_secs()),
            100 * 3600,
            HOUR
        ));
    }

    #[test]
    fn the_round_is_timed_by_when_it_started_not_by_when_it_ended() {
        // The round started an interval ago and is still running, so the next
        // round waits for it rather than running on top of it.
        assert!(round_due(
            true,
            Some(100 * 3600 - HOUR.as_secs()),
            100 * 3600 + 60,
            HOUR
        ));
    }
}
