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
        enabled: row.enabled,
        position: row.position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_survives_the_round_trip_through_a_row() {
        let original = RoutingRule {
            no_resolve: false,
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
    fn an_unknown_kind_falls_back_to_the_default() {
        let row = RoutingRuleRow {
            no_resolve: false,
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
