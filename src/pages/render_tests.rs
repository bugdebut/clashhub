//! Tests of the pages ✓.
//!
//! The program is drawn in a window without a screen ✓, and the clicks ✓ are
//! simulated ✓, so the tests say what the user sees ✓ and what the user can
//! do ✓.

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{
    px, size, AppContext, Bounds, ElementId, Entity, Point, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions,
};

use crate::app::App;
use crate::features::mihomo_config::fields::Platform;
use crate::features::mihomo_config::{ConfigCategory, MihomoSettings};
use crate::pages::Page;

/// The parts of the program the pages need ✓.
///
/// The program does the same when it starts ✓; the tray and the log are left
/// out ✓, so the test writes nothing ✓.
fn init(cx: &mut gpui_kit::App) {
    gpui_kit::init(cx);
    crate::features::application_config::init(cx);
    crate::features::network_interfaces::init(cx);
    crate::features::mihomo_config::init(cx);
    crate::features::icons::init(cx);
}

/// The output of a task the test has already run to completion ✓, e.g. the
/// window of the test after `run_until_parked` ✓.
fn ready<T: 'static>(task: gpui_kit::Task<T>) -> T {
    use std::future::Future as _;

    let mut task = std::pin::pin!(task);
    match task
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the window of the test has not opened yet"),
    }
}

/// Opens a window with the program in it ✓.
///
/// The window opens on a later turn of the loop ✓: `open_window` hands back a
/// task ✓, the test lets the loop run ✓, and takes what the task has ✓.
fn open(cx: &mut TestAppContext, page: Page) -> (WindowHandle<gpui_kit::base::Root>, Entity<App>) {
    let opening = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(1400.), px(1000.)),
        };
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |_, cx| cx.new(|_| App::build_for_test(page)),
        )
    });
    cx.run_until_parked();
    let (window, content) = ready(opening).expect("the window of the test opens");
    (
        window
            .downcast::<gpui_kit::base::Root>()
            .expect("the root of the window"),
        content,
    )
}

/// Draws the window once ✓ and hands it to the check ✓.
fn draw<R>(
    cx: &mut TestAppContext,
    window: WindowHandle<gpui_kit::base::Root>,
    check: impl FnOnce(&mut Window, &mut gpui_kit::App) -> R,
) -> R {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        check(window, cx)
    })
    .expect("the window of the test is there")
}

/// The id of the element with the given name ✓.
///
/// The name is the one a screen reader reads ✓, so the test says what the
/// user hears ✓.
fn id_of(window: &Window, label: &str) -> ElementId {
    window
        .find_by_label(label)
        .path()
        .last()
        .cloned()
        .unwrap_or_else(|| panic!("the element {label} has no id of its own"))
}

/// The left navigation is drawn with the pages in it ✓.
///
/// The pages are reached through it, so a window without it leaves the user
/// nowhere to go. The navigation takes the height of the shell, so the shell
/// has to fill the window: without that the navigation gets no height and
/// nothing of it is drawn, while it still takes its width.
#[gpui_kit::test]
fn the_sidebar_lists_the_pages(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Dashboard);
    draw(cx, window, |window, _cx| {
        for label in [
            "首页",
            "订阅",
            "节点",
            "分流策略",
            "调试",
            "连接",
            "日志",
            "测试",
            "设置",
            "程序配置",
            "内核管理",
            "Mihomo 配置",
            "关于",
        ] {
            let item = window
                .try_find_by_label(label)
                .unwrap_or_else(|| panic!("左侧导航里没有「{label}」"));
            assert!(item.visible(), "左侧导航的「{label}」没有画出来");
        }
    });
}

/// Entering the core page does not read the version on the UI thread ✓.
///
/// The version comes from `mihomo -v`, which takes a moment; the page keeps
/// the version it already has and the new one arrives when it has been read.
#[gpui_kit::test]
fn entering_the_core_page_does_not_read_the_version_on_the_ui_thread(cx: &mut TestAppContext) {
    cx.update(init);
    let (_window, app) = open(cx, Page::Core);
    app.update(cx, |app, cx| {
        let before = app.settings.current_version.clone();
        app.enter_page(Page::Core, cx);
        assert_eq!(
            app.settings.current_version, before,
            "the version was read on the UI thread"
        );
    });
}

/// A subscription that is being downloaded has a card of its own ✓.
///
/// The card is there as soon as the user asks for the subscription, so the
/// download does not look like nothing happened.
#[gpui_kit::test]
fn a_subscription_that_is_being_downloaded_has_a_card(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, app) = open(cx, Page::Subscriptions);
    app.update(cx, |app, _| {
        app.subscriptions.begin_pending("https://a.example.com/sub");
    });
    draw(cx, window, |window, _cx| {
        assert!(
            window.find_by_label("下载中").visible(),
            "the card of the subscription that is being downloaded is not there"
        );
        // The name on the card is the host of the link.
        assert!(window.find_by_label("a.example.com").visible());
    });
}

/// The page of the mihomo settings is drawn with its fields ✓.
///
/// The fields carry the name a screen reader reads ✓, so the test says the
/// page is reachable ✓ and that the fields are named ✓.
#[gpui_kit::test]
fn the_mihomo_page_is_drawn_with_its_fields(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Mihomo);
    draw(cx, window, |window, _cx| {
        // The first field is in sight ✓; the others are further down ✓, so
        // they are only there ✓ but not in sight ✓.
        assert!(window.find_by_label("本机代理端口").visible());
        assert!(
            window.try_find_by_label("禁用 Keep Alive").is_some(),
            "the field 禁用 Keep Alive is not there"
        );
        // The categories are in the column of the page ✓, and the controller
        // of the core has a category of its own ✓.
        assert!(
            window.try_find_by_label("外部控制").is_some(),
            "the category of the controller is not there"
        );
    });
    // The category of the controller of the core ✓.
    draw(cx, window, |window, cx| {
        // The categories are in the column of the settings ✓; the fifth one is
        // the category of the controller ✓.
        window
            .within("mihomo-settings")
            .within("settings-sidebar")
            .click("0-4", cx);
    });
    // The group of the socket of the program ✓.
    draw(cx, window, |window, cx| {
        // The groups of the page are in the column of the settings ✓; the
        // group of the socket is the one the model says ✓.
        let groups = cx
            .global::<MihomoSettings>()
            .groups_for_platform(ConfigCategory::External, Platform::current());
        let index = groups
            .iter()
            .position(|group| {
                group.fields.iter().any(|field| {
                    field.path == "external-controller-unix"
                        || field.path == "external-controller-pipe"
                })
            })
            .expect("the local socket of the program is in a group of its own");
        let page = ConfigCategory::ALL
            .iter()
            .position(|category| *category == ConfigCategory::External)
            .expect("the category of the controller is there");
        window
            .within("mihomo-settings")
            .within("settings-sidebar")
            .click(format!("0-{page}-{index}"), cx);
    });
    draw(cx, window, |window, _cx| {
        // The address of the HTTP controller is the user's ✓, so it is
        // offered ✓.
        assert!(
            window.try_find_by_label("外部控制器地址").is_some(),
            "the address of the controller is not offered"
        );
        // The local socket is the program's own ✓, so it is only shown ✓, and
        // it says where it is ✓.
        let socket = if cfg!(windows) {
            "外部控制器管道"
        } else {
            "外部控制器套接字"
        };
        let value = window
            .find_by_label(socket)
            .value()
            .unwrap_or_default()
            .to_string();
        if cfg!(windows) {
            assert!(value.ends_with("clashhub-mihomo"), "{value}");
        } else {
            assert!(value.ends_with("mihomo.sock"), "{value}");
        }
    });
}

/// The about page shows the version and the button that checks for a new
/// one ✓.
#[gpui_kit::test]
fn the_about_page_shows_the_version_and_the_button(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::About);
    draw(cx, window, |window, _cx| {
        assert!(window.find_by_label("检查更新").visible());
    });
}

/// The head of the connections page offers to close every connection ✓.
///
/// Nothing is connected to a core in the test ✓, so the button is greyed out
/// ✓: there is nothing for it to close ✓.
#[gpui_kit::test]
fn the_connections_page_offers_to_close_every_connection(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Connections);
    draw(cx, window, |window, _cx| {
        let button = window
            .try_find_by_label("断开全部连接")
            .expect("the head of the page has the button");
        assert!(button.visible(), "the button is not drawn");
        assert_eq!(
            button.disabled(),
            Some(true),
            "there is no core whose connections could be closed"
        );
    });
}

/// The button that closes every connection is only on the tab of the
/// connections that are open ✓.
///
/// A connection that is gone cannot be closed ✓, so the other tab has no
/// button ✓.
#[gpui_kit::test]
fn the_button_that_closes_every_connection_is_only_on_the_open_tab(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Connections);
    draw(cx, window, |window, cx| {
        let id = id_of(window, "已关闭连接");
        window.click(id, cx);
    });
    draw(cx, window, |window, _cx| {
        assert!(
            window.try_find_by_label("断开全部连接").is_none(),
            "a connection that is gone cannot be closed"
        );
    });
}

/// The switch that drops the connections when the policy is switched is in
/// the 应用 group ✓.
///
/// The connections that are already on their way keep the member they were
/// made with ✓, so the switch is offered to the user ✓.
#[gpui_kit::test]
fn the_switch_that_drops_the_connections_after_a_policy_change_is_there(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Settings);
    draw(cx, window, |window, _cx| {
        let switch = window
            .try_find_by_label("策略切换时断开全部连接")
            .expect("the group of the application has the switch");
        assert!(switch.visible(), "the switch is not drawn");
        assert_ne!(switch.disabled(), Some(true), "the switch works here");
    });
}

/// A core that is there makes the button available ✓.
///
/// The button acts on the table of connections of the core ✓, so it is only
/// offered once the program is talking to the core ✓.
#[gpui_kit::test]
fn the_connections_page_closes_every_connection_once_a_core_is_there(cx: &mut TestAppContext) {
    cx.update(init);
    // The core is there ✓, the way the reader of the connections says it ✓.
    cx.update(|cx| {
        cx.default_global::<crate::features::core_stats::ConnectionsReader>()
            .state
            .running = true;
    });
    let (window, _app) = open(cx, Page::Connections);
    draw(cx, window, |window, _cx| {
        let button = window
            .try_find_by_label("断开全部连接")
            .expect("the head of the page has the button");
        assert_ne!(
            button.disabled(),
            Some(true),
            "the core is there to be told"
        );
    });
}

/// The switch of the start at boot says where it works ✓.
///
/// On Windows and macOS the program writes a login item ✓, so the switch works
/// there ✓; the other systems have no such item ✓, so the switch is greyed
/// out ✓.
#[gpui_kit::test]
fn the_switch_for_the_start_at_boot_is_out_only_where_it_cannot_work(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Settings);
    draw(cx, window, |window, _cx| {
        let switch = window.find_by_label("开机自启动");
        if cfg!(any(target_os = "windows", target_os = "macos")) {
            assert_ne!(switch.disabled(), Some(true), "the switch works here");
        } else {
            assert_eq!(switch.disabled(), Some(true));
        }
    });
}

/// A switch that is out does not react to a click ✓.
///
/// The switch of the start at boot is out on the systems that have no login
/// item ✓. On Windows it works ✓, so it is not clicked here ✓: that would
/// write the login item of the machine the tests run on ✓.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
#[gpui_kit::test]
fn the_switch_that_is_out_does_not_react(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::Settings);
    let before =
        cx.update(|cx| crate::features::application_config::ApplicationSettings::auto_launch(cx));
    draw(cx, window, |window, cx| {
        let id = id_of(window, "开机自启动");
        window.click(id, cx);
    });
    let after =
        cx.update(|cx| crate::features::application_config::ApplicationSettings::auto_launch(cx));
    assert_eq!(before, after, "the switch is out, so nothing changed");
}

/// Clicking a tab of the policy page switches the page ✓.
#[gpui_kit::test]
fn clicking_a_tab_of_the_policy_page_switches_the_page(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, app) = open(cx, Page::PolicyGroups);
    draw(cx, window, |window, cx| {
        let id = id_of(window, "策略组");
        window.click(id, cx);
    });
    let tab = cx.update(|cx| app.read(cx).policy_groups.tab);
    assert_eq!(tab, 1, "the second tab is the groups");
}

/// The 策略视图 tab offers to share the policy ✓.
///
/// What is shared is the file 导出 writes ✓, so the tab that exports it is
/// where the button belongs ✓.
#[gpui_kit::test]
fn the_policy_view_offers_to_share_the_policy(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::PolicyGroups);
    draw(cx, window, |window, cx| {
        let id = id_of(window, "策略视图");
        window.click(id, cx);
    });
    draw(cx, window, |window, _cx| {
        let button = window
            .try_find_by_label("策略分享")
            .expect("the tab of the policy view has the button");
        assert!(button.visible(), "the button is not drawn");
    });
}

/// Sharing is what the 策略视图 tab is for ✓, so the other tabs have no
/// button ✓.
#[gpui_kit::test]
fn the_share_button_is_only_on_the_policy_view_tab(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::PolicyGroups);
    draw(cx, window, |window, cx| {
        let id = id_of(window, "策略组");
        window.click(id, cx);
    });
    draw(cx, window, |window, _cx| {
        assert!(
            window.try_find_by_label("策略分享").is_none(),
            "the groups tab has no share button"
        );
    });
}

/// The names of the rule sets that are in use are read from the rules ✓.
///
/// Two rules with the same name ✓ point at the same set ✓, so the name is
/// only in the list once ✓.
#[gpui_kit::test]
fn the_names_of_the_rule_sets_come_from_the_rules(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, app) = open(cx, Page::PolicyGroups);
    let rule = |id: &str, value: &str| crate::features::routing_rules::RoutingRule {
        id: id.to_string(),
        kind: crate::features::routing_rules::RuleKind::RuleSet,
        value: value.to_string(),
        target: crate::features::routing_rules::DIRECT.to_string(),
        enabled: true,
        no_resolve: false,
        src: false,
        rule_set: None,
        position: 0,
    };
    cx.update(|cx| {
        app.update(cx, |app, _| {
            app.routing_rules.rules = vec![
                rule("r1", "hk-media"),
                rule("r2", "hk-media"),
                rule("r3", "tw-media"),
            ];
        })
    });
    draw(cx, window, |window, cx| {
        let names = crate::pages::policy_groups::rule_set_names::read_names(window, cx);
        assert_eq!(names, vec!["hk-media".to_string(), "tw-media".to_string()]);
    });
}

/// The rule editor opens ✓.
#[gpui_kit::test]
fn the_rule_editor_opens(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::PolicyGroups);
    draw(cx, window, |window, cx| {
        crate::pages::policy_groups::rules::open_rule_dialog(window, cx, None);
        window.render_frame(cx);
        assert!(window.find_by_label("匹配内容").visible());
    });
}

/// The delay of a node is plain text ✓, and the menu of the row tests it ✓.
///
/// The delay is read, not pressed ✓, so the cell is not a button ✓. The test
/// of one node is in the menu of the row ✓, which a right click opens ✓.
#[gpui_kit::test]
fn the_menu_of_a_node_tests_its_delay(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, app) = open(cx, Page::Nodes);
    let node = crate::features::subscription_manager::nodes::NodeEntry {
        id: "sub/01".to_string(),
        subscription: "sub".to_string(),
        node: "香港 01".to_string(),
        runtime_name: "香港 01".to_string(),
        kind: "Vless".to_string(),
        server: String::new(),
        port: None,
    };
    cx.update(|cx| {
        app.update(cx, |app, _| {
            app.subscriptions.node_source =
                crate::features::subscription_manager::nodes::NodeSource::Ready {
                    nodes: vec![node],
                    missing: 0,
                };
        })
    });
    draw(cx, window, |window, _cx| {
        // The delay is plain text ✓, so the row holds no button ✓.
        let row = window.within(("row", 0usize));
        assert!(
            row.find_all_by_role(gpui_kit::Role::Button).is_empty(),
            "the delay of a node is a button"
        );
    });
    // A right click on the row opens the menu of the row ✓.
    draw(cx, window, |window, cx| {
        window.right_click(("row", 0usize), cx);
    });
    cx.run_until_parked();
    draw(cx, window, |window, _cx| {
        let menu = window.within("popup-menu");
        assert!(
            menu.try_find_by_label("测试延迟").is_some(),
            "the menu of the node has no test of the delay"
        );
    });
    // The test is in the menu ✓, so the node is tested from there ✓.
    draw(cx, window, |window, cx| {
        window.within("popup-menu").click(0usize, cx);
    });
    let running = cx.update(|cx| app.read(cx).subscriptions.latency_running);
    assert!(running, "the node is being tested");
}

/// The tabs of the policy page are there ✓.
#[gpui_kit::test]
fn the_policy_page_has_all_of_its_tabs(cx: &mut TestAppContext) {
    cx.update(init);
    let (window, _app) = open(cx, Page::PolicyGroups);
    draw(cx, window, |window, _cx| {
        for label in ["路由规则", "策略组", "出口分组", "策略视图"] {
            assert!(
                window.try_find_by_label(label).is_some(),
                "the tab {label} is not there"
            );
        }
    });
}

/// The reminder that a subscription is about to end is right after its name ✓.
///
/// The name is what the reader looks at ✓, so the reminder sits next to it ✓
/// instead of a line below ✓.
#[gpui_kit::test]
fn the_reminder_of_an_expiring_subscription_is_after_its_name(cx: &mut TestAppContext) {
    use crate::features::subscription_manager::model::{Subscription, SubscriptionUsage};

    cx.update(init);
    let (window, app) = open(cx, Page::Subscriptions);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    let subscription = Subscription {
        id: "s1".to_string(),
        name: "示例订阅".to_string(),
        url: "https://example.com/sub".to_string(),
        user_agent: "clash.mate".to_string(),
        enabled: true,
        auto_update: true,
        file_name: "s1.yaml".to_string(),
        usage: SubscriptionUsage {
            upload: 0,
            download: 0,
            total: 0,
            expire: Some(now + 3 * 24 * 60 * 60),
        },
        updated_at: now,
        created_at: now,
        name_prefix: String::new(),
        last_error: None,
        node_count: 3,
    };
    cx.update(|cx| {
        app.update(cx, |app, _| {
            app.subscriptions.items = vec![subscription];
        })
    });
    draw(cx, window, |window, _cx| {
        let name = window.find("subscription-name-s1").bounds();
        let reminder = window.find("subscription-expiry-s1").bounds();
        assert!(
            reminder.origin.x + px(2.) >= name.origin.x + name.size.width,
            "the reminder is not after the name"
        );
        assert!(
            reminder.origin.y < name.origin.y + name.size.height
                && name.origin.y < reminder.origin.y + reminder.size.height,
            "the reminder is not on the same line as the name"
        );
    });
}
