//! The exit groups the program ships with.
//!
//! The file `src/config/default_exit_groups.yaml` holds the groups: a name, the
//! regular expression that picks the nodes, and the icon the group shows. They
//! are the groups a user usually wants, so a new installation starts with them.
//!
//! The groups are ordinary groups once they are in the database: they can be
//! renamed, their conditions changed, disabled and deleted. A group the
//! machine already has by name is not replaced — a name the user gave comes
//! first.

use serde_yaml::Value;

use crate::features::node_groups::{
    Condition, ConditionField, ConditionOperator, GroupKind, NodeGroup,
};

/// The file the preset groups come from.
pub const DEFAULT_EXIT_GROUPS_YAML: &str = include_str!("../../config/default_exit_groups.yaml");

/// The groups the program ships with.
///
/// Every group picks its nodes with one regular expression ✓, on the name the
/// node page shows ✓, and shows the icon the file gives it ✓.
pub fn groups() -> Result<Vec<NodeGroup>, String> {
    groups_of(DEFAULT_EXIT_GROUPS_YAML)
}

/// The groups of a file with the shape of the one the program ships with.
fn groups_of(content: &str) -> Result<Vec<NodeGroup>, String> {
    let document: Value = serde_yaml::from_str(content)
        .map_err(|error| format!("预置出口分组文件解析失败：{error}"))?;
    let list = document
        .get("groups")
        .and_then(Value::as_sequence)
        .ok_or("预置出口分组文件里没有 groups")?;
    let mut groups = Vec::new();
    for (position, value) in list.iter().enumerate() {
        let Some(mapping) = value.as_mapping() else {
            continue;
        };
        let Some(name) = text(mapping, "name") else {
            continue;
        };
        let Some(pattern) = text(mapping, "pattern") else {
            continue;
        };
        let mut group = NodeGroup::new(name);
        group.position = position as i64;
        group.conditions = vec![Condition {
            field: ConditionField::Name,
            operator: ConditionOperator::Matches,
            value: pattern,
        }];
        group.icon = text(mapping, "icon");
        // The strategy of the group: the country groups pick by themselves ✓,
        // the others are picked by hand ✓.
        if let Some(kind) = text(mapping, "type") {
            group.kind = GroupKind::from_config_name(&kind).unwrap_or_default();
        }
        groups.push(group);
    }
    Ok(groups)
}

/// The preset groups the machine does not have yet.
///
/// A group the machine has by name ✓ is left alone ✓: the name the user gave
/// comes first ✓.
pub fn missing(presets: &[NodeGroup], existing: &[NodeGroup]) -> Vec<NodeGroup> {
    presets
        .iter()
        .filter(|preset| !existing.iter().any(|group| group.name == preset.name))
        .cloned()
        .collect()
}

/// The text of a field of the file.
fn text(mapping: &serde_yaml::Mapping, key: &str) -> Option<String> {
    mapping
        .get(Value::String(key.to_string()))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preset_groups_are_the_ones_the_file_names() {
        let groups = groups().unwrap();
        assert_eq!(groups.len(), 33);
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(names[0], "香港");
        assert_eq!(names[21], "专线节点");
        assert_eq!(names[28], "AI专用");
        assert_eq!(names[32], "游戏加速");
    }

    #[test]
    fn every_preset_group_picks_its_nodes_with_one_regular_expression() {
        for group in groups().unwrap() {
            assert_eq!(group.conditions.len(), 1, "{}", group.name);
            let condition = &group.conditions[0];
            assert_eq!(condition.field, ConditionField::Name, "{}", group.name);
            assert_eq!(
                condition.operator,
                ConditionOperator::Matches,
                "{}",
                group.name
            );
            assert!(
                crate::features::node_groups::regex_problem(&condition.value).is_none(),
                "{}: {:?}",
                group.name,
                condition.value
            );
            assert!(group.enabled, "{}", group.name);
        }
    }

    #[test]
    fn the_regular_expression_of_a_preset_group_is_the_one_that_was_given() {
        let groups = groups().unwrap();
        let hong_kong = groups
            .iter()
            .find(|group| group.name == "香港")
            .expect("there is a group for Hong Kong");
        assert_eq!(
            hong_kong.conditions[0].value,
            "(?i)(🇭🇰|(?:^|[^A-Za-z])HK(?:G)?(?:[^A-Za-z]|$)|香港|深港)"
        );
    }

    #[test]
    fn the_groups_the_machine_already_has_are_left_alone() {
        let mut mine = NodeGroup::new("香港".to_string());
        mine.conditions = vec![Condition {
            field: ConditionField::Name,
            operator: ConditionOperator::Contains,
            value: "HK".to_string(),
        }];
        let missing = missing(&groups().unwrap(), &[mine]);
        assert_eq!(
            missing.len(),
            32,
            "the group the machine has is not added again"
        );
        assert!(
            !missing.iter().any(|group| group.name == "香港"),
            "the group of the machine is the one that stays"
        );
    }
    /// The country groups pick by themselves ✓ (自动选择 ✓), the other
    /// groups are picked by hand ✓ (手动选择 ✓).
    #[test]
    fn the_country_groups_pick_by_themselves_and_the_others_by_hand() {
        let groups = groups().unwrap();
        let kind = |name: &str| {
            groups
                .iter()
                .find(|group| group.name == name)
                .unwrap_or_else(|| panic!("there is a group for {name}"))
                .kind
        };
        for country in [
            "香港",
            "台湾",
            "日本",
            "新加坡",
            "美国",
            "韩国",
            "英国",
            "德国",
            "加拿大",
            "澳大利亚",
            "法国",
            "荷兰",
            "俄罗斯",
            "土耳其",
            "阿根廷",
            "印度",
            "马来西亚",
            "泰国",
            "越南",
            "菲律宾",
            "巴西",
        ] {
            assert_eq!(kind(country), GroupKind::UrlTest, "{country}");
        }
        for other in [
            "专线节点",
            "精品优化",
            "普通BGP",
            "原生家宽",
            "低倍率",
            "标准倍率",
            "高倍率",
            "AI专用",
            "流媒体解锁",
            "EMBY专线",
            "大流量下载",
            "游戏加速",
        ] {
            assert_eq!(kind(other), GroupKind::Select, "{other}");
        }
    }

    /// A preset group keeps the icon the file gives it ✓.
    #[test]
    fn a_preset_group_keeps_the_icon_the_file_gives_it() {
        let groups = groups_of(
            "groups:\n  - name: 香港\n    pattern: 'HK'\n    icon: https://example.com/hk.png\n",
        )
        .unwrap();
        assert_eq!(
            groups[0].icon.as_deref(),
            Some("https://example.com/hk.png")
        );
        // A group without an icon has none ✓.
        let plain = groups_of("groups:\n  - name: 日本\n    pattern: 'JP'\n").unwrap();
        assert_eq!(plain[0].icon, None);
    }
}
