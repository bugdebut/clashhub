//! Feature pages. Each page has its own source module and stable page ID.

use gpui_kit::*;

use crate::app::App;

mod about;
pub mod components;
mod connections;
pub mod dashboard;
pub mod initialization;
mod logs;
mod nodes;
pub mod policy_groups;
#[cfg(test)]
mod render_tests;
pub mod settings;
mod subscriptions;
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    Initialization,
    Subscriptions,
    Nodes,
    PolicyGroups,
    Connections,
    Logs,
    Tests,
    Settings,
    Core,
    Mihomo,
    About,
}

impl Page {
    /// The stable id of the page, the way `docs/ui-map.md` names it.
    ///
    /// The status bar used to show it; now only the tests read it, so that the
    /// ids stay what they are.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Dashboard => "page.dashboard",
            Self::Initialization => "page.initialization",
            Self::Subscriptions => "page.subscriptions",
            Self::Nodes => "page.nodes",
            Self::PolicyGroups => "page.policy_groups",
            Self::Connections => "page.connections",
            Self::Logs => "page.logs",
            Self::Tests => "page.tests",
            Self::Settings => "page.settings",
            Self::Core => "page.core",
            Self::Mihomo => "page.mihomo",
            Self::About => "page.about",
        }
    }

    /// The name of the page, as the user sees it.
    ///
    /// The status bar used to show it; now only the tests read it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "首页",
            Self::Initialization => "初始化",
            Self::Subscriptions => "订阅",
            Self::Nodes => "节点",
            Self::PolicyGroups => "分流策略",
            Self::Connections => "连接",
            Self::Logs => "日志",
            Self::Tests => "测试",
            Self::Settings => "程序配置",
            Self::Core => "内核管理",
            Self::Mihomo => "Mihomo 配置",
            Self::About => "关于",
        }
    }

    /// Whether the page shows the connections of the core.
    ///
    /// The connections arrive a few times a second; a page that does not show
    /// them is not redrawn for them.
    pub const fn shows_connections(self) -> bool {
        matches!(self, Self::Connections | Self::PolicyGroups)
    }

    /// Whether the page shows the log of the core.
    pub const fn shows_logs(self) -> bool {
        matches!(self, Self::Logs)
    }
}

/// The workspace dispatches to the selected page module. Keep page-specific UI
/// out of `ui/shell.rs` and `ui/workspace.rs`.
pub fn render(page: Page, app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    match page {
        Page::Dashboard => dashboard::render(app, window, cx),
        Page::Initialization => initialization::render(app, cx),
        Page::Subscriptions => subscriptions::render(app, window, cx),
        Page::Nodes => nodes::render(app, window, cx),
        Page::PolicyGroups => policy_groups::render(app, window, cx),
        Page::Connections => connections::render(app, window, cx),
        Page::Logs => logs::render(app, window, cx),
        Page::Tests => tests::render(app, window, cx),
        Page::Settings => settings::render(app, window, cx),
        Page::Core => settings::core::render(app, window, cx),
        Page::Mihomo => settings::global_settings::render(window, cx),
        Page::About => about::render(app, cx),
    }
}

#[cfg(test)]
mod page_tests {
    use super::Page;

    #[test]
    fn navigation_page_ids_and_titles_are_stable() {
        let pages = [
            (Page::Dashboard, "page.dashboard", "首页"),
            (Page::Subscriptions, "page.subscriptions", "订阅"),
            (Page::Nodes, "page.nodes", "节点"),
            (Page::PolicyGroups, "page.policy_groups", "分流策略"),
            (Page::Connections, "page.connections", "连接"),
            (Page::Logs, "page.logs", "日志"),
            (Page::Tests, "page.tests", "测试"),
            (Page::Settings, "page.settings", "程序配置"),
            (Page::Core, "page.core", "内核管理"),
            (Page::Mihomo, "page.mihomo", "Mihomo 配置"),
            (Page::About, "page.about", "关于"),
        ];

        for (page, id, title) in pages {
            assert_eq!(page.id(), id);
            assert_eq!(page.title(), title);
        }
    }

    #[test]
    fn only_the_pages_that_show_the_connections_are_redrawn_for_them() {
        assert!(Page::Connections.shows_connections());
        // The policy view counts the connections of every link.
        assert!(Page::PolicyGroups.shows_connections());
        assert!(!Page::Nodes.shows_connections());
        assert!(!Page::Dashboard.shows_connections());
        assert!(!Page::Logs.shows_connections());
    }

    #[test]
    fn only_the_log_page_is_redrawn_for_the_log() {
        assert!(Page::Logs.shows_logs());
        assert!(!Page::Nodes.shows_logs());
        assert!(!Page::Connections.shows_logs());
        assert!(!Page::Dashboard.shows_logs());
    }
}

#[cfg(test)]
mod draw_safety_tests {
    use std::path::Path;

    /// What a page must not do while it is drawn.
    ///
    /// The pieces are put together at run time ✓, so this file does not count
    /// as one of the offenders ✓.
    const FORBIDDEN: [&str; 4] = [
        concat!("core_service::", "is_installed"),
        concat!("core_service::", "is_running"),
        concat!("std::process::", "Command"),
        concat!("std::thread::", "sleep"),
    ];

    /// The thread that draws the window is the one the user waits on ✓: a page
    /// that asks the system while it is drawn freezes the whole program for as
    /// long as the answer takes ✓. The core page once started `schtasks` on
    /// every frame ✓, and every frame took seconds ✓.
    #[test]
    fn no_page_asks_the_system_while_it_is_drawn() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("pages");
        let mut offenders = Vec::new();
        collect(&root, &mut offenders);
        assert!(
            offenders.is_empty(),
            "these pages ask the system while they are drawn: {offenders:?}"
        );
    }

    fn collect(directory: &Path, offenders: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, offenders);
                continue;
            }
            if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };
            for needle in FORBIDDEN {
                if source.contains(needle) {
                    offenders.push(format!("{}: {needle}", path.display()));
                }
            }
        }
    }
}
