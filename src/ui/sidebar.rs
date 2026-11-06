use gpui_kit::assets::IconName;
use gpui_kit::component::sidebar::{Sidebar, SidebarMenu, SidebarMenuItem};
use gpui_kit::*;

use crate::{app::App, pages::Page};

/// Region ID: shell.sidebar
/// Aliases: 左侧导航, 侧边栏, 项目导航
pub fn render(current_page: Page, cx: &mut Context<App>) -> Sidebar<SidebarMenu> {
    Sidebar::new("main-sidebar")
        .collapsible(false)
        .w(px(224.0))
        .h_full()
        .child(
            SidebarMenu::new()
                .child(page_item(
                    "首页",
                    Page::Dashboard,
                    IconName::House,
                    current_page,
                    cx,
                ))
                .child(page_item(
                    "代理",
                    Page::Proxy,
                    IconName::Globe,
                    current_page,
                    cx,
                ))
                .child(page_item(
                    "订阅",
                    Page::Subscriptions,
                    IconName::Rss,
                    current_page,
                    cx,
                ))
                .child(page_item(
                    "节点",
                    Page::Nodes,
                    IconName::Network,
                    current_page,
                    cx,
                ))
                .child(page_item(
                    "分流策略",
                    Page::PolicyGroups,
                    IconName::Route,
                    current_page,
                    cx,
                ))
                .child(
                    SidebarMenuItem::new("调试")
                        .icon(IconName::Bug)
                        .default_open(true)
                        .click_to_toggle(true)
                        .children([
                            page_item_without_icon("连接", Page::Connections, current_page, cx),
                            page_item_without_icon("日志", Page::Logs, current_page, cx),
                            page_item_without_icon("测试", Page::Tests, current_page, cx),
                        ]),
                )
                .child(
                    SidebarMenuItem::new("设置")
                        .icon(IconName::Settings)
                        .default_open(true)
                        .click_to_toggle(true)
                        .children([
                            page_item_without_icon("程序配置", Page::Settings, current_page, cx),
                            page_item_without_icon("规则配置", Page::Rules, current_page, cx),
                            page_item_without_icon("内核管理", Page::Core, current_page, cx),
                            page_item_without_icon("Mihomo 配置", Page::Mihomo, current_page, cx),
                        ]),
                )
                .child(page_item(
                    "关于",
                    Page::About,
                    IconName::Info,
                    current_page,
                    cx,
                )),
        )
}

fn page_item(
    label: &'static str,
    target: Page,
    icon: IconName,
    current_page: Page,
    cx: &mut Context<App>,
) -> SidebarMenuItem {
    page_item_without_icon(label, target, current_page, cx).icon(icon)
}

fn page_item_without_icon(
    label: &'static str,
    target: Page,
    current_page: Page,
    cx: &mut Context<App>,
) -> SidebarMenuItem {
    SidebarMenuItem::new(label)
        .active(current_page == target)
        .on_click(cx.listener(move |app, _, _, cx| {
            app.enter_page(target, cx);
        }))
}
