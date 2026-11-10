//! Feature pages. Each page has its own source module and stable page ID.

use gpui_kit::*;

use crate::app::App;

mod about;
pub mod components;
mod connections;
pub mod dashboard;
mod empty;
pub mod initialization;
mod logs;
mod nodes;
pub mod policy_groups;
pub mod projects;
mod proxy;
pub mod settings;
mod subscriptions;
pub mod tasks;
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    Initialization,
    Proxy,
    Subscriptions,
    Nodes,
    PolicyGroups,
    Connections,
    Logs,
    Tests,
    Settings,
    Rules,
    Core,
    Mihomo,
    About,
    #[allow(dead_code)]
    Projects,
    #[allow(dead_code)]
    Tasks,
}

impl Page {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Dashboard => "page.dashboard",
            Self::Initialization => "page.initialization",
            Self::Proxy => "page.proxy",
            Self::Subscriptions => "page.subscriptions",
            Self::Nodes => "page.nodes",
            Self::PolicyGroups => "page.policy_groups",
            Self::Connections => "page.connections",
            Self::Logs => "page.logs",
            Self::Tests => "page.tests",
            Self::Settings => "page.settings",
            Self::Rules => "page.rules",
            Self::Core => "page.core",
            Self::Mihomo => "page.mihomo",
            Self::About => "page.about",
            Self::Projects => "page.projects",
            Self::Tasks => "page.tasks",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "首页",
            Self::Initialization => "初始化",
            Self::Proxy => "代理",
            Self::Subscriptions => "订阅",
            Self::Nodes => "节点",
            Self::PolicyGroups => "分流策略",
            Self::Connections => "连接",
            Self::Logs => "日志",
            Self::Tests => "测试",
            Self::Settings => "程序配置",
            Self::Rules => "规则配置",
            Self::Core => "内核管理",
            Self::Mihomo => "Mihomo 配置",
            Self::About => "关于",
            Self::Projects => "项目管理",
            Self::Tasks => "任务中心",
        }
    }
}

/// The workspace dispatches to the selected page module. Keep page-specific UI
/// out of `ui/shell.rs` and `ui/workspace.rs`.
pub fn render(page: Page, app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    match page {
        Page::Dashboard => dashboard::render(app, window, cx),
        Page::Initialization => initialization::render(app, cx),
        Page::Proxy => proxy::render(cx),
        Page::Subscriptions => subscriptions::render(app, window, cx),
        Page::Nodes => nodes::render(app, window, cx),
        Page::PolicyGroups => policy_groups::render(app, window, cx),
        Page::Connections => connections::render(window, cx),
        Page::Logs => logs::render(app, window, cx),
        Page::Tests => tests::render(cx),
        Page::Settings => settings::render(app, window, cx),
        Page::Rules => settings::rules::render(cx),
        Page::Core => settings::core::render(app, window, cx),
        Page::Mihomo => settings::global_settings::render(window, cx),
        Page::About => about::render(cx),
        Page::Projects => projects::render(cx),
        Page::Tasks => tasks::render(cx),
    }
}

#[cfg(test)]
mod page_tests {
    use super::Page;

    #[test]
    fn navigation_page_ids_and_titles_are_stable() {
        let pages = [
            (Page::Dashboard, "page.dashboard", "首页"),
            (Page::Proxy, "page.proxy", "代理"),
            (Page::Subscriptions, "page.subscriptions", "订阅"),
            (Page::Nodes, "page.nodes", "节点"),
            (Page::PolicyGroups, "page.policy_groups", "分流策略"),
            (Page::Connections, "page.connections", "连接"),
            (Page::Logs, "page.logs", "日志"),
            (Page::Tests, "page.tests", "测试"),
            (Page::Settings, "page.settings", "程序配置"),
            (Page::Rules, "page.rules", "规则配置"),
            (Page::Core, "page.core", "内核管理"),
            (Page::Mihomo, "page.mihomo", "Mihomo 配置"),
            (Page::About, "page.about", "关于"),
        ];

        for (page, id, title) in pages {
            assert_eq!(page.id(), id);
            assert_eq!(page.title(), title);
        }
    }
}
