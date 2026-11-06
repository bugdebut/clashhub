# 0005：GPUI Kit 语义主题与按需 Lucide 资源

## 背景

固定 RGB 假设应用始终为深色，与 GPUI Kit 可切换主题冲突，导致组件文字与容器背景来自不同模式。

## 决策

UI 使用 GPUI Kit 语义主题色，主题状态由全局 Theme 持有。Lucide 图标统一通过 `gpui_kit::component::Icon` 与 `gpui_kit::assets::IconName` 使用。资源由 `gpui_kit::assets` 重导出接口提供，并以 ExtraIcons 仅注册实际使用的 Sun/Moon；项目不直接依赖 `gpui-kit-assets`。

## 备选与后果

不采用 `lucide-gpui`，避免引入另一套 GPUI 类型；不采用 `AllAssets`，避免完整图标体积。页面需传入 Context 以读取主题，后续新增 UI 应遵循相同规则。

## 回退

回退提交可恢复固定色与默认 Assets；assets 依赖应与 GPUI Kit 同升同退。
