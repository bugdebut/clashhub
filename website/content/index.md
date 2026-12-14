---
title: ClashHub
description: mihomo 内核的桌面客户端：订阅、节点、分流规则、连接、日志，都在一个窗口里。
---

::u-page-hero
---
orientation: horizontal
---

#title
mihomo 的桌面客户端，[点着用]{.text-primary}。

#description
订阅、节点、分流规则、连接、日志 —— 这些平时散在 YAML 里的东西，它都放进一个窗口，点点就能改。
改完它照旧写成 mihomo 认识的配置，真正干活的内核还是你那个 mihomo，不是另起一套。

#links
  :::u-button
  ---
  to: /start/install
  size: xl
  trailing-icon: i-lucide-arrow-right
  ---
  下载安装
  :::

  :::u-button
  ---
  icon: i-simple-icons-github
  color: neutral
  variant: outline
  size: xl
  to: https://github.com/bugdebut/clashhub
  target: _blank
  ---
  看源码
  :::

#default
  ::shot{name="overview" caption="概览页：本机出口地址的报告、流量曲线、内核内存"}
  ::
::

::u-page-section
#title
它帮你省掉哪些事

#features
  :::u-page-feature
  ---
  icon: i-lucide-rss
  ---
  #title
  订阅：粘链接就行

  #description
  支持 mihomo 的 YAML、Base64，也认 `ss://` / `vmess://` / `trojan://` / `vless://` 这类分享链接。
  卡片上写着节点数和上次更新时间，到期前七天会提醒。
  :::

  :::u-page-feature
  ---
  icon: i-lucide-server
  ---
  #title
  节点：一张表看全

  #description
  延迟分色，能单测也能成组测。测出来的延迟存进数据库，内核没开的时候也还看得见。
  :::

  :::u-page-feature
  ---
  icon: i-lucide-waypoints
  ---
  #title
  分流：四层在一页

  #description
  路由规则 → 策略组 → 出口分组 → 节点，外加一张桑基图看流量往哪走。整套策略能导出成一个 YAML，也能把别人的导进来。
  :::

  :::u-page-feature
  ---
  icon: i-lucide-activity
  ---
  #title
  连接：看得见每条走了哪条线

  #description
  内核当前的连接一条条列出来，命中哪条规则、走了哪条链路一目了然。可以断一条，也可以一次全断。
  :::

  :::u-page-feature
  ---
  icon: i-lucide-terminal
  ---
  #title
  内核：不用开终端

  #description
  装、起、停、换版本、看日志都在窗口里。TUN 要管理员权限的那一步，它也会说清楚要做什么。
  :::

  :::u-page-feature
  ---
  icon: i-lucide-refresh-cw
  ---
  #title
  升级：它自己换掉自己

  #description
  关于页点「检查更新」。Windows 上它下载、核对 SHA-256，然后换掉自己重新启动；macOS 上下 dmg，拖进「应用程序」。
  :::
::

::u-page-section
#title
每个页面做什么

#description
点开任何一页都能看到它在窗口里的样子。

#default
  :::u-page-grid
    :::card
    ---
    icon: i-lucide-layout-dashboard
    title: 概览
    to: /pages/overview
    ---
    出口地址的 IP 综合报告（数据来自 IPOK）、上下行流量曲线、内核内存。
    :::

    :::card
    ---
    icon: i-lucide-rss
    title: 订阅
    to: /pages/subscriptions
    ---
    添加、编辑、更新订阅，看每条的节点数与更新时间。
    :::

    :::card
    ---
    icon: i-lucide-server
    title: 节点
    to: /pages/nodes
    ---
    所有节点一张表：延迟、协议、UDP/UOT/TFO 能力、所属订阅。
    :::

    :::card
    ---
    icon: i-lucide-waypoints
    title: 分流策略
    to: /pages/policy
    ---
    路由规则、策略组、出口分组、策略视图四个页签。
    :::

    :::card
    ---
    icon: i-lucide-activity
    title: 连接
    to: /pages/connections
    ---
    当前连接与已关闭连接，能断单条也能全断。
    :::

    :::card
    ---
    icon: i-lucide-scroll-text
    title: 日志
    to: /pages/logs
    ---
    程序日志与内核日志，可暂停、可翻历史。
    :::

    :::card
    ---
    icon: i-lucide-flask-conical
    title: 测试
    to: /pages/tests
    ---
    出口检测、解锁检测。
    :::

    :::card
    ---
    icon: i-lucide-settings
    title: 设置
    to: /pages/settings
    ---
    程序配置、内核管理、Mihomo 配置。
    :::
  :::
::

::u-page-section
#title
装上就能用

#description
Windows、macOS、Linux 都有包。第一次打开会先把内核和几个 geo 数据文件下到数据目录，约 38 MB。

#links
  :::u-button
  ---
  to: /start/install
  size: lg
  trailing-icon: i-lucide-arrow-right
  ---
  怎么装
  :::

  :::u-button
  ---
  to: https://github.com/bugdebut/clashhub/releases/latest
  target: _blank
  color: neutral
  variant: outline
  size: lg
  icon: i-lucide-download
  ---
  最新版本
  :::
::
