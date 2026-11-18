//! Reads and writes the routing rules.
//!
//! The rules live in the application's SQLite database, next to the policy
//! groups they point at. The order the user arranged them in is kept in the
//! `position` column, so the order survives a restart.

use crate::features::subscription_manager::store::{RoutingRuleRow, SubscriptionStore};

use super::{RoutingRule, RuleKind};

/// Reads the rules from the database, in the order they are tried in.
pub fn load(store: &SubscriptionStore) -> Result<Vec<RoutingRule>, String> {
    Ok(store
        .list_routing_rules()?
        .iter()
        .map(rule_from_row)
        .collect())
}

/// Writes a rule.
pub fn save(store: &SubscriptionStore, rule: &RoutingRule) -> Result<(), String> {
    store.save_routing_rule(&rule_to_row(rule))
}

/// Removes a rule.
pub fn delete(store: &SubscriptionStore, id: &str) -> Result<(), String> {
    store.delete_routing_rule(id)
}

/// The row a rule is stored as.
fn rule_to_row(rule: &RoutingRule) -> RoutingRuleRow {
    RoutingRuleRow {
        id: rule.id.clone(),
        kind: rule.kind.config_name().to_string(),
        value: rule.value.clone(),
        target: rule.target.clone(),
        no_resolve: rule.no_resolve,
        src: rule.src,
        rule_set: rule
            .rule_set
            .as_ref()
            .map(|set| serde_json::to_string(set).unwrap_or_default())
            .unwrap_or_default(),
        enabled: rule.enabled,
        position: rule.position,
    }
}

/// The rule a stored row describes.
fn rule_from_row(row: &RoutingRuleRow) -> RoutingRule {
    RoutingRule {
        id: row.id.clone(),
        kind: RuleKind::ALL
            .into_iter()
            .find(|kind| kind.config_name() == row.kind)
            .unwrap_or_default(),
        value: row.value.clone(),
        target: row.target.clone(),
        no_resolve: row.no_resolve,
        src: row.src,
        rule_set: if row.rule_set.trim().is_empty() {
            None
        } else {
            serde_json::from_str(&row.rule_set).ok()
        },
        enabled: row.enabled,
        position: row.position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::routing_rules::{RuleSet, RuleSetBehavior, RuleSetFormat, RuleSetKind};

    #[test]
    fn a_rule_survives_the_round_trip_through_a_row() {
        let original = RoutingRule {
            no_resolve: false,
            src: false,
            rule_set: None,
            id: "r1".to_string(),
            kind: RuleKind::DomainSuffix,
            value: "google.com".to_string(),
            target: "p1".to_string(),
            enabled: false,
            position: 4,
        };
        let row = rule_to_row(&original);
        assert_eq!(row.kind, "DOMAIN-SUFFIX");
        assert_eq!(row.position, 4);
        assert!(!row.enabled);
        assert_eq!(rule_from_row(&row), original);
    }

    #[test]
    fn the_settings_of_a_rule_set_survive_the_round_trip_through_a_row() {
        let mut original = RoutingRule {
            id: "r1".to_string(),
            kind: RuleKind::RuleSet,
            value: "hk-media".to_string(),
            target: "p1".to_string(),
            enabled: true,
            no_resolve: false,
            src: true,
            rule_set: None,
            position: 0,
        };
        original.rule_set = Some(RuleSet {
            kind: RuleSetKind::Http,
            url: "https://example.com/hk-media.txt".to_string(),
            behavior: RuleSetBehavior::Classical,
            format: RuleSetFormat::Text,
            interval: 86400,
            path: "./ruleset/hk-media.txt".to_string(),
            payload: String::new(),
        });
        original.src = true;
        let row = rule_to_row(&original);
        assert!(row.rule_set.contains("hk-media.txt"));
        assert!(row.src);
        assert_eq!(rule_from_row(&row), original);
    }

    #[test]
    fn an_unknown_kind_falls_back_to_the_default() {
        let row = RoutingRuleRow {
            no_resolve: false,
            src: false,
            rule_set: String::new(),
            id: "r1".to_string(),
            kind: "SOMETHING".to_string(),
            value: String::new(),
            target: "t".to_string(),
            enabled: true,
            position: 0,
        };
        assert_eq!(rule_from_row(&row).kind, RuleKind::default());
    }
}
