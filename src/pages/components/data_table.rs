//! The shell the tables of the program share.
//!
//! The table component of GPUI Kit keeps the width of the columns and their
//! order in its own state, and it asks the delegate for the columns every
//! time it builds them. The delegate therefore has to answer in the order the
//! table is showing, and it has to remember the widths the user dragged out —
//! otherwise the next refresh of the data throws them away.
//!
//! [`TableShell`] is that memory: the columns, their order and widths, the
//! sort that is on, and the filter. The delegates of the pages use it, and
//! only draw the contents of the cells.
//!
//! The filter is the other half of the shell: the rows a table shows are the
//! rows that pass the filter, sorted. Both live in the delegate, because the
//! table asks the delegate for the rows it shows.

use gpui_kit::base::SelectableText;
use gpui_kit::component::button::Toggle;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::table::{
    Column, ColumnFixed, ColumnSort, TableDelegate, TableEvent, TableState,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::TextStyleRefinement;
use gpui_kit::*;

/// A cell whose content stands in the middle of the row ✓.
///
/// The table draws the cell as a plain box ✓, so the content of a cell would
/// stick to the top of the row ✓ — this puts it in the middle ✓.
///
/// The id is the id of the cell ✓, so the selection and the hover of the table
/// can tell the cells apart ✓.
pub fn cell(id: impl Into<ElementId>, content: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .h_full()
        .flex()
        .items_center()
        .child(content)
        .into_any_element()
}

/// The text of a cell ✓.
///
/// The text is drawn with [`SelectableText`] ✓, so the reader can select it
/// with the mouse ✓ and copy it ✓ (the window needs the layer of the text
/// selection ✓ — see the application ✓).
///
/// The style is optional ✓: without one ✓ the text is drawn the way the table
/// draws it ✓.
///
/// The text stands in the middle of the row ✓ — the table draws the cell as a
/// plain box ✓, so the text would stick to the top of the row ✓.
pub fn cell_text(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    style: Option<TextStyleRefinement>,
) -> AnyElement {
    let element = SelectableText::new(id, text);
    let element = match style {
        Some(style) => element.text_style(style),
        None => element,
    };
    // The text cannot be styled on its own ✓, so it sits in a box ✓, and the
    // box stands in the middle of the row ✓.
    div()
        .h_full()
        .flex()
        .items_center()
        .child(element)
        .into_any_element()
}

/// One column of a table.
#[derive(Clone, Debug)]
pub struct TableColumn {
    /// The key of the column; the delegate uses it to know what to draw.
    pub key: &'static str,
    /// The name shown in the header.
    pub name: &'static str,
    /// The width the column starts at.
    pub width: f32,
    /// Whether the column can be sorted by clicking its header.
    pub sortable: bool,
    /// The side the column is pinned to, if it is pinned at all.
    pub fixed: Option<ColumnFixed>,
    /// Whether the text of the column is right-aligned.
    pub right: bool,
    /// Whether the text of the column is centered.
    pub center: bool,
}

impl TableColumn {
    /// A column of the given width that can be sorted.
    pub fn new(key: &'static str, name: &'static str, width: f32) -> Self {
        Self {
            key,
            name,
            width,
            sortable: true,
            fixed: None,
            right: false,
            center: false,
        }
    }

    /// The text of the column is centered.
    pub fn text_center(mut self) -> Self {
        self.center = true;
        self
    }

    /// The column is pinned to the left.
    pub fn fixed_left(mut self) -> Self {
        self.fixed = Some(ColumnFixed::Left);
        self
    }

    /// The text of the column is right-aligned.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }
}

/// The colour of the text of a button of the group filter.
///
/// The button of a level of the log is the colour of that level ✓, so the
/// reader sees what the button filters by ✓.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupColor {
    /// The colour of an error.
    Danger,
    /// The colour of a warning.
    Warning,
    /// The colour of something that is only read when looking for it.
    Muted,
}

/// One button of the group filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupButton {
    /// The text on the button.
    pub label: &'static str,
    /// The value the button filters by; an empty value means "everything".
    pub value: &'static str,
    /// The colour of the text on the button, when it has one of its own.
    pub color: Option<GroupColor>,
}

impl GroupButton {
    /// A button whose text has the colour of the page.
    pub const fn new(label: &'static str, value: &'static str) -> Self {
        Self {
            label,
            value,
            color: None,
        }
    }

    /// A button whose text has a colour of its own.
    pub const fn colored(label: &'static str, value: &'static str, color: GroupColor) -> Self {
        Self {
            label,
            value,
            color: Some(color),
        }
    }
}

/// The state a table shares: the columns, their order and widths, the sort
/// that is on, and the filter.
///
/// The table component keeps the widths and the order in its own state and
/// tells the shell about them, so the two stay in step: the shell answers
/// [`TableShell::column`] in the order the table is showing, with the widths
/// the user dragged out.
pub struct TableShell {
    /// The columns, in the order they were defined.
    columns: Vec<TableColumn>,
    /// Which column is shown at which place. The place is the index on the
    /// screen, the column is the index into `columns`.
    order: Vec<usize>,
    /// The width of every column, by the column's own index.
    widths: Vec<f32>,
    /// The column that is sorted, and how it is sorted.
    sort: Option<(&'static str, ColumnSort)>,
    /// The text the rows are filtered by.
    keyword: String,
    /// The groups the rows are filtered by.
    groups: Vec<String>,
}

impl TableShell {
    /// A shell over the given columns, in the order they are defined.
    pub fn new(columns: Vec<TableColumn>) -> Self {
        let widths = columns.iter().map(|column| column.width).collect();
        let order = (0..columns.len()).collect();
        Self {
            columns,
            order,
            widths,
            sort: None,
            keyword: String::new(),
            groups: Vec::new(),
        }
    }

    /// How many columns the table has.
    pub fn columns_count(&self) -> usize {
        self.columns.len()
    }

    /// The column shown at the given place.
    ///
    /// The place is the index on the screen, which follows the order the user
    /// dragged the columns into.
    pub fn column(&self, place: usize) -> Column {
        let Some(&base) = self.order.get(place) else {
            return Column::new("", "");
        };
        let definition = &self.columns[base];
        let mut column = Column::new(definition.key, definition.name).width(px(self.widths[base]));
        if definition.right {
            column = column.text_right();
        }
        if definition.center {
            column = column.text_center();
        }
        if let Some(fixed) = definition.fixed {
            column = column.fixed(fixed);
        }
        if definition.sortable {
            // The column that is not sorted shows the arrows of the table, so
            // the user knows it can be sorted.
            let order = match self.sort {
                Some((key, order)) if key == definition.key => order,
                _ => ColumnSort::Default,
            };
            column = column.sort(order);
        }
        column
    }

    /// The key of the column shown at the given place.
    pub fn key_at(&self, place: usize) -> &'static str {
        self.order
            .get(place)
            .map(|base| self.columns[*base].key)
            .unwrap_or_default()
    }

    /// The name of the column shown at the given place.
    pub fn name_at(&self, place: usize) -> &'static str {
        self.order
            .get(place)
            .map(|base| self.columns[*base].name)
            .unwrap_or_default()
    }

    /// Whether the column shown at the given place can be sorted.
    pub fn sortable_at(&self, place: usize) -> bool {
        self.order
            .get(place)
            .map(|base| self.columns[*base].sortable)
            .unwrap_or_default()
    }

    /// Remembers the widths the user dragged out.
    ///
    /// The widths come in the order the columns are shown in.
    pub fn set_widths(&mut self, widths: &[Pixels]) {
        for (place, width) in widths.iter().enumerate() {
            if let Some(&base) = self.order.get(place) {
                self.widths[base] = f32::from(*width);
            }
        }
    }

    /// Remembers that a column was moved to another place.
    pub fn move_column(&mut self, from: usize, to: usize) {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return;
        }
        let base = self.order.remove(from);
        self.order.insert(to, base);
    }

    /// The column that is sorted, and how it is sorted.
    pub fn sort(&self) -> Option<(&'static str, ColumnSort)> {
        self.sort
    }

    /// Sorts by the column shown at the given place.
    pub fn set_sort(&mut self, place: usize, order: ColumnSort) {
        let Some(key) = self.order.get(place).map(|base| self.columns[*base].key) else {
            return;
        };
        self.sort = Some((key, order));
    }

    /// Sorts by the given column from the start.
    pub fn sort_by_key(&mut self, key: &'static str, order: ColumnSort) {
        self.sort = Some((key, order));
    }

    /// The text the rows are filtered by.
    pub fn keyword(&self) -> &str {
        &self.keyword
    }

    /// Filters the rows by the given text.
    pub fn set_keyword(&mut self, keyword: impl Into<String>) {
        self.keyword = keyword.into();
    }

    /// The groups the rows are filtered by.
    ///
    /// A row is kept when its group is one of them; no group at all keeps
    /// every row.
    pub fn groups(&self) -> &[String] {
        &self.groups
    }

    /// Filters the rows by the given groups.
    pub fn set_groups(&mut self, groups: Vec<String>) {
        self.groups = groups;
    }

    /// Whether the group of a row is one of the groups of the filter.
    pub fn in_groups(&self, group: &str) -> bool {
        self.groups.is_empty() || self.groups.iter().any(|selected| selected == group)
    }

    /// Whether the text holds the keyword of the filter.
    pub fn matches(&self, text: &str) -> bool {
        contains_ignore_case(text, &self.keyword)
    }
}

/// Whether the text holds the keyword, ignoring the case of the letters.
///
/// The letters are compared without changing them, so no copy of the text is
/// made for every row of every table.
pub fn contains_ignore_case(text: &str, keyword: &str) -> bool {
    if keyword.is_empty() {
        return true;
    }
    let text = text.as_bytes();
    let keyword = keyword.as_bytes();
    if keyword.len() > text.len() {
        return false;
    }
    text.windows(keyword.len()).any(|window| {
        window
            .iter()
            .zip(keyword)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

/// A delegate whose rows are filtered and sorted by a shell.
pub trait ShellDelegate: TableDelegate {
    /// The shell of the table: the columns, the sort and the filter.
    fn shell(&self) -> &TableShell;

    /// The shell of the table, to change it.
    fn shell_mut(&mut self) -> &mut TableShell;

    /// Works out which rows are shown, and in which order.
    ///
    /// It is called after the filter or the sort changed, and after the rows
    /// of the table changed.
    fn rebuild_rows(&mut self);
}

/// The controls of a table: the filter bar.
///
/// The controls are kept in the window, so the filter stays while the page is
/// open. They also listen to the table, so the shell learns the widths the
/// user dragged out and the order the user dragged the columns into.
pub struct TableControls<D: ShellDelegate> {
    /// The keyword box.
    input: Entity<InputState>,
    /// The table the controls belong to.
    table: Entity<TableState<D>>,
    /// The buttons of the group filter.
    groups: Vec<GroupButton>,
    /// The prefix of the names of the buttons, so two tables on one page do
    /// not share them.
    prefix: &'static str,
    /// The subscription to the keyword box.
    _input_subscription: Subscription,
    /// The subscription to the table, which says when a column was resized or
    /// moved.
    _table_subscription: Subscription,
}

impl<D: ShellDelegate> TableControls<D> {
    /// Creates the controls of the given table.
    ///
    /// `groups` are the buttons of the group filter: the text on the button
    /// and the value it filters by. An empty value means "everything".
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        table: Entity<TableState<D>>,
        prefix: &'static str,
        groups: &[GroupButton],
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("按关键字筛选"));

        let input_subscription = {
            let table = table.clone();
            cx.subscribe_in(
                &input,
                window,
                move |_controls, input, event: &InputEvent, _window, cx| {
                    if !matches!(event, InputEvent::Change) {
                        return;
                    }
                    let keyword = input.read(cx).value().to_string();
                    table.update(cx, |table, cx| {
                        let delegate = table.delegate_mut();
                        delegate.shell_mut().set_keyword(keyword);
                        delegate.rebuild_rows();
                        // The rows of the table changed ✓, so the table has to
                        // read them again ✓ — otherwise the old ones stay on
                        // the screen ✓.
                        table.refresh(cx);
                        cx.notify();
                    });
                },
            )
        };

        let table_subscription = {
            let table = table.clone();
            let emitter = table.clone();
            cx.subscribe_in(
                &emitter,
                window,
                move |_controls, _table, event: &TableEvent, _window, cx| match event {
                    TableEvent::ColumnWidthsChanged(widths) => {
                        table.update(cx, |table, _cx| {
                            table.delegate_mut().shell_mut().set_widths(widths);
                        });
                    }
                    TableEvent::MoveColumn(from, to) => {
                        table.update(cx, |table, _cx| {
                            table.delegate_mut().shell_mut().move_column(*from, *to);
                        });
                    }
                    _ => {}
                },
            )
        };

        Self {
            input,
            table,
            groups: groups.to_vec(),
            prefix,
            _input_subscription: input_subscription,
            _table_subscription: table_subscription,
        }
    }

    /// The buttons of the group filter.
    ///
    /// The button of the group that is on is drawn as pressed. The controls
    /// are told to draw themselves again after a click, so the button that is
    /// on is the one the user picked.
    fn group_buttons(
        &self,
        current: Option<&str>,
        entity_id: EntityId,
        theme: &gpui_kit::component::Theme,
    ) -> Vec<AnyElement> {
        self.groups
            .iter()
            .map(|group| {
                let table = self.table.clone();
                let value = group.value.to_string();
                let on = current == Some(value.as_str());
                let color = group.color.map(|color| match color {
                    GroupColor::Danger => theme.danger,
                    GroupColor::Warning => theme.warning,
                    GroupColor::Muted => theme.muted_foreground,
                });
                Toggle::new(format!("{}-group-{value}", self.prefix))
                    .label(group.label)
                    .when_some(color, |this, color| this.text_color(color))
                    .checked(on)
                    .on_click(move |_, _, cx| {
                        table.update(cx, |table, cx| {
                            let delegate = table.delegate_mut();
                            delegate.shell_mut().set_groups(if value.is_empty() {
                                Vec::new()
                            } else {
                                vec![value.clone()]
                            });
                            delegate.rebuild_rows();
                            cx.notify();
                        });
                        cx.notify(entity_id);
                    })
                    .into_any_element()
            })
            .collect()
    }
}

impl<D: ShellDelegate> Render for TableControls<D> {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The group that is on is read out of the shell of the table, so the
        // buttons and the rows always agree.
        let current = self
            .table
            .read(cx)
            .delegate()
            .shell()
            .groups()
            .first()
            .cloned();
        let input = self.input.clone();
        let theme = cx.theme();
        let groups = self.group_buttons(current.as_deref(), cx.entity_id(), theme);

        div()
            .flex()
            .items_center()
            .gap_2()
            // The buttons of the filter come first ✓, so the reader sees what
            // is filtered by before the box he types in ✓.
            .when(!groups.is_empty(), |this| {
                this.child(div().flex().items_center().gap_1().children(groups))
            })
            .child(Input::new(&input).aria_label("按关键字筛选").w(px(240.)))
    }
}

#[cfg(test)]
mod tests {
    use super::{contains_ignore_case, TableColumn, TableShell};
    use gpui_kit::component::table::ColumnSort;
    use gpui_kit::px;

    fn shell() -> TableShell {
        TableShell::new(vec![
            TableColumn::new("a", "甲", 100.),
            TableColumn::new("b", "乙", 120.),
            TableColumn::new("c", "丙", 140.),
        ])
    }

    #[test]
    fn the_columns_start_in_the_order_they_are_defined_in() {
        let shell = shell();
        assert_eq!(shell.columns_count(), 3);
        assert_eq!(shell.key_at(0), "a");
        assert_eq!(shell.key_at(2), "c");
        assert_eq!(shell.column(1).name, "乙");
    }

    #[test]
    fn a_moved_column_changes_the_order_the_table_is_asked_in() {
        let mut shell = shell();
        shell.move_column(2, 0);
        assert_eq!(shell.key_at(0), "c");
        assert_eq!(shell.key_at(1), "a");
        assert_eq!(shell.key_at(2), "b");
        // The column that was moved keeps its own width.
        assert_eq!(f32::from(shell.column(0).width), 140.);
    }

    #[test]
    fn a_column_moved_out_of_the_way_keeps_the_order_of_the_others() {
        let mut shell = shell();
        shell.move_column(0, 2);
        assert_eq!(shell.key_at(0), "b");
        assert_eq!(shell.key_at(1), "c");
        assert_eq!(shell.key_at(2), "a");
    }

    #[test]
    fn a_move_out_of_the_table_is_ignored() {
        let mut shell = shell();
        shell.move_column(0, 9);
        shell.move_column(9, 0);
        assert_eq!(shell.key_at(0), "a");
        assert_eq!(shell.key_at(2), "c");
    }

    #[test]
    fn the_widths_the_user_dragged_out_are_remembered() {
        let mut shell = shell();
        shell.set_widths(&[px(200.), px(210.), px(220.)]);
        assert_eq!(f32::from(shell.column(0).width), 200.);
        assert_eq!(f32::from(shell.column(2).width), 220.);
    }

    #[test]
    fn the_widths_follow_the_columns_when_they_are_moved() {
        let mut shell = shell();
        shell.set_widths(&[px(200.), px(210.), px(220.)]);
        shell.move_column(0, 2);
        // The column that was moved keeps the width it was given.
        assert_eq!(f32::from(shell.column(2).width), 200.);
        assert_eq!(f32::from(shell.column(0).width), 210.);
    }

    #[test]
    fn the_sorted_column_is_the_one_that_was_clicked() {
        let mut shell = shell();
        assert_eq!(shell.sort(), None);
        shell.set_sort(1, ColumnSort::Descending);
        assert_eq!(shell.sort(), Some(("b", ColumnSort::Descending)));
        // The other columns show the arrows of the table.
        assert_eq!(shell.column(0).sort, Some(ColumnSort::Default));
        assert_eq!(shell.column(1).sort, Some(ColumnSort::Descending));
    }

    #[test]
    fn the_sort_follows_the_column_when_it_is_moved() {
        let mut shell = shell();
        shell.set_sort(0, ColumnSort::Ascending);
        shell.move_column(0, 2);
        assert_eq!(shell.sort(), Some(("a", ColumnSort::Ascending)));
        assert_eq!(shell.column(2).sort, Some(ColumnSort::Ascending));
        assert_eq!(shell.column(0).sort, Some(ColumnSort::Default));
    }

    #[test]
    fn the_keyword_is_matched_without_looking_at_the_case() {
        assert!(contains_ignore_case("ERROR happened", "error"));
        assert!(contains_ignore_case("error happened", "ERROR"));
        assert!(contains_ignore_case("an error happened", "err"));
        assert!(!contains_ignore_case("nothing happened", "error"));
        assert!(contains_ignore_case("anything", ""));
    }

    #[test]
    fn an_empty_keyword_keeps_every_row() {
        let mut shell = shell();
        assert!(shell.matches("anything"));
        shell.set_keyword("abc");
        assert!(shell.matches("xxabcxx"));
        assert!(!shell.matches("xyz"));
    }
}
