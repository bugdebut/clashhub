//! The names of the rule sets, offered under the field that names one.
//!
//! The name of a rule set is the content of the rule that points at it, so
//! two rules with the same name point at the same set. The field that carries
//! the name therefore has to spell it exactly, and the names that are already
//! in use are offered under the field (the way an HTML `<input list>` does):
//! the user picks one instead of typing it.
//!
//! The field still takes any text: a name that is not in the list is a new
//! rule set, and the user may want that.

use gpui_kit::component::input::InputState;
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::component::IndexPath;
use gpui_kit::*;

use crate::features::routing_rules::RuleKind;
use crate::pages::settings::app_entity;

/// The names of the rule sets that are in use ✓.
///
/// The name of a rule set is the content of the rule that points at it ✓, so
/// the names are the contents of the rules of the kind 规则集 ✓.
pub fn read_names(window: &mut Window, cx: &mut gpui_kit::App) -> Vec<String> {
    let Some(app) = app_entity(window, cx) else {
        return Vec::new();
    };
    let app = app.read(cx);
    let mut names: Vec<String> = app
        .routing_rules
        .rules
        .iter()
        .filter(|rule| rule.kind == RuleKind::RuleSet)
        .map(|rule| rule.value.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The names of the rule sets that are in use.
pub struct RuleSetNames {
    /// Every name there is.
    all: Vec<String>,
    /// The names that match what the user typed.
    matching: Vec<String>,
    /// The name that is picked.
    selected: Option<IndexPath>,
    /// The field the name goes into.
    input: Entity<InputState>,
}

impl RuleSetNames {
    /// The names that are in use, and the field they go into.
    pub fn new(all: Vec<String>, input: Entity<InputState>) -> Self {
        Self {
            matching: all.clone(),
            all,
            selected: None,
            input,
        }
    }
}

impl ListDelegate for RuleSetNames {
    type Item = ListItem;

    /// Keeps the names that match what the user typed.
    fn perform_search(
        &mut self,
        query: &str,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        self.matching = matching(&self.all, query);
        Task::ready(())
    }

    fn items_count(&self, _section: usize, _cx: &App) -> usize {
        self.matching.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let name = self.matching.get(ix.row)?;
        Some(ListItem::new(ix.row).child(name.clone()))
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    /// Writes the name that is picked into the field ✓.
    fn confirm(
        &mut self,
        _secondary: bool,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        let Some(ix) = self.selected else {
            return;
        };
        let Some(name) = self.matching.get(ix.row).cloned() else {
            return;
        };
        self.input
            .update(cx, |input, cx| input.replace_all(name, window, cx));
    }
}

/// The names that match what the user typed.
///
/// The name that is typed has to be inside the name of the rule set ✓, so a
/// few letters are enough ✓.
fn matching(all: &[String], query: &str) -> Vec<String> {
    let query = query.trim().to_lowercase();
    all.iter()
        .filter(|name| query.is_empty() || name.to_lowercase().contains(&query))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::matching;

    fn names() -> Vec<String> {
        vec!["hk-media".to_string(), "tw-media".to_string()]
    }

    #[test]
    fn an_empty_search_offers_every_name() {
        assert_eq!(matching(&names(), "").len(), 2);
    }

    #[test]
    fn the_search_finds_a_name_inside_the_typed_letters() {
        assert_eq!(matching(&names(), "media").len(), 2);
        assert_eq!(matching(&names(), "hk"), vec!["hk-media".to_string()]);
    }

    #[test]
    fn the_search_does_not_care_about_the_case() {
        assert_eq!(matching(&["HK-Media".to_string()], "hk").len(), 1);
    }

    #[test]
    fn a_name_that_is_not_there_is_not_offered() {
        assert!(matching(&names(), "jp").is_empty());
    }
}
