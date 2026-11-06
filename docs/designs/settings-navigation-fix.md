# 设计：侧栏导航交互修复

使用 `gpui_kit::component::button::Button` 替代普通 Div 的自定义点击区域。Button 负责标准鼠标交互和选中样式，listener 仍只修改 `App::current_page` 并调用 `cx.notify()`；页面内容与路由分发不变。
