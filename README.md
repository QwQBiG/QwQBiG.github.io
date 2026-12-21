# MyWeb-Rust

这是[我的博客](https://iqwqi.win/)的 Rust 版。文章、诗歌和静态资源都在这个仓库里，下载后就能独立构建。现在可以从首页点 Posts 看技术文章，按系列、标签和月份找文章，点 Poetry 翻诗集，用 Search 搜索文章和诗歌，点时钟打开计时器，点照片进入画廊，也可以从日历翻到某一天的作品。点导航卡片上的头像可以看历年作品，点 Friends 进入友链。

[手机长图](docs/mobile.png) · [架构与迁移顺序](docs/architecture.md) · [双端验证](docs/verification.md) · [技术选型与实验](docs/library-review.md) · [贡献指南](CONTRIBUTING.md)

![桌面首页，中央立绘周围是导航、日历、最新文章和音乐播放器](docs/desktop.png)

## 项目结构

| 目录 | 内容 |
| --- | --- |
| [src/content](src/content/) | 技术文章和诗歌的 Markdown 原稿 |
| [site](site/src/) | 内容解析、页面渲染和静态发布 |
| [web](web/) | 独立的 WASM 页面模块、首屏交互和共用 UI |
| [static](static/) | 样式、字体、图片、音乐和校对过的图表 |
| [tools/xtask](tools/xtask/) | 原生 Rust 构建、检查与预览工具 |
| [docs](docs/) | 架构、选型和双端验证记录 |

## 本地预览

Dioxus 在构建时生成静态 HTML。首页的[启动模块](web/startup/src/lib.rs)随文档一起送到浏览器，主模块还在下载时就能播放音乐、记住立绘点击和切换日历月份。页面交互都用 Rust 编写，构建时会生成浏览器加载 WebAssembly 用的 JavaScript。

使用 Rust 1.100.1 和下列工具即可复现本地构建。无需 Node.js 或原站仓库。安装 Binaryen 后，脚本会自动调用 `wasm-opt` 压缩 WASM。

```sh
rustup target add wasm32-unknown-unknown
rustup component add rustfmt clippy
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo install static-web-server --version 2.44.4 --locked
./preview.sh
```

打开 [127.0.0.1:4391](http://127.0.0.1:4391/)。也可以直接打开[倒计时](http://127.0.0.1:4391/timer/)、[秒表](http://127.0.0.1:4391/timer/#stopwatch)或[毫秒计时](http://127.0.0.1:4391/timer/#precision)。三个模式可以同时运行，各自暂停和重置。

端口被占用时可用 `PORT=4393 ./preview.sh`。预览服务运行时，修改代码后执行 `./build.sh`，刷新页面即可。

| 命令 | 用途 |
| --- | --- |
| `./build.sh` | 构建静态站点到 `dist/` |
| `./build.sh check` | 检查格式、运行原生和 WASM 目标的 Clippy、测试并构建 |
| `./build.sh bench` 或 `cargo x bench` | 用同一批输入运行三次原生渲染，输出阶段耗时和包大小，保留当前预览 |
| `./preview.sh` | 构建并启动本地预览 |

在仓库根目录执行 `export PATH="$PWD/tools:$PATH"` 后，也可用 `cargo x build`、`cargo x check` 和 `cargo x preview`。两组命令共用同一个临时目录管理入口。`cargo x clean` 检查清理结果，遇到其他构建的临时目录只报告路径。

每次构建都在临时目录里生成整个站点，成功后替换 `dist/`，失败时保留上一版预览。请把改动写在源文件里，别直接编辑 `dist/`。脚本退出时会清理本次编译的临时文件，下次编译会花更多时间。

## 写文章和诗

在[技术文章](src/content/cs/posts/)或[诗歌](src/content/poetry/posts/)目录下新建 Markdown 文件。例如，`src/content/cs/posts/Notebook.md` 会生成 `/cs/posts/notebook/`。文件开头填写 YAML，正文直接用 Markdown 写。

```markdown
---
title: "读书笔记"
date: 2026-01-21T10:00:00+08:00
tags: ["Rust"]
---

今天读到了一段有意思的代码。
```

- 只写日期时，`2026-01-21` 按 UTC 零点计算。要指定发表时间，用带时区的 RFC 3339 格式。日历和归档按东八区分日。
- 写系列时，可以参考 [Rust 系列目录](src/content/cs/posts/RustSeries/index.md)。写诗时，可以参考[《前言》](src/content/poetry/posts/folder-01/ST000_前言.md)的体裁、诗摘和置顶设置。
- `draft: true` 跳过页面生成。`hidden: true` 会生成可直达的页面，标记为 `noindex, nofollow`，不进入公开目录、搜索、RSS 和站点地图。两者都不能保护隐私，公开仓库里的源文件人人可读。
- 把插图放进 `static/images/`，正文用 `![说明](/images/example.webp)` 引用。已发表作品尽量保留原路径，旧链接和 Waline 评论都靠它定位。

保存后执行 `./build.sh`，首页统计、日历、目录和搜索索引都会一起更新。若要试用另一份内容，可执行 `CONTENT_DIR=path/to/content ./build.sh`。该目录必须同时包含 `cs/` 和 `poetry/`，仅本次构建使用它。再次执行 `./build.sh` 就会读回仓库里的内容。

### 画图

在正文写一个 `mermaid` 代码块即可。

````markdown
```mermaid
flowchart LR
    A[浏览器] --> B[下载]
```
````

构建时，Rust 用 `mmdflux` 把新图和修改过的图转成静态 SVG。支持流程图（`flowchart`、`graph`）、时序图（`sequenceDiagram`）、类图（`classDiagram`）和状态图（`stateDiagram-v2`）的常用语法。旧图的源码保持不变时，继续使用已校对的 SVG。请在预览中检查连线和文字位置。

不支持 `click` 交互，也不保证兼容 Mermaid 的所有语法。遇到不支持的图种、解析警告或无效输出，构建会停止并指出文章路径和图块序号。修改 Markdown 后重新构建即可。

### 构建结果

`dist/` 包含静态页面、媒体、浏览器模块、[搜索索引](http://127.0.0.1:4391/posts.json)、[最新 20 篇作品的 RSS](http://127.0.0.1:4391/rss.xml)、[站点地图](http://127.0.0.1:4391/sitemap-index.xml)、`robots.txt`、`404.html` 和分享图 `ZhenXun.png`。静态托管需从域名根路径提供这些文件，并支持 `application/wasm`、压缩和音频分段请求。本地构建不会发布到线上。

## 四季阅读日历

点首页月历里的日期，或直接打开[同一天的九篇文章](http://127.0.0.1:4391/calendar/#2026-03-05)。点月份可以跳到其他年份，按方向键逐日或逐周移动。手机上左右滑动下方的阅读栏就能换篇，读完返回会停在原来的位置。

[日历](http://127.0.0.1:4391/calendar/)跟随本地日期。当天没有新作时，先看往年同日的作品，再从[公开诗歌](src/content/poetry/posts/)里挑一句。点诗题就能读到全文。

## 画廊

打开[画廊](http://127.0.0.1:4391/gallery/)，七张照片会从中心依次展开。拖动照片后，同一浏览器下次会把它送回你摆好的位置。点击照片放大，左右滑动或按方向键翻页，按 Esc 关闭。系统开启“减少动态效果”时会直接显示照片墙。

[图片清单](static/generated/gallery/manifest.json)和各尺寸的 AVIF、WebP 已随仓库保存。更新图片时请一起更新清单和对应文件，保留原照片的 `id`，旧布局才能继续使用。

## 个人页与友链

在 [About](http://127.0.0.1:4391/about/) 里，每一圈代表一年，每道刻线对应一篇文章或一首诗。点圆环或下方的年份就能换年。点 View works 翻到当年的作品，复制地址栏里的链接可以分享[某一年](http://127.0.0.1:4391/about/#year-2023)。每张唱片最多六年，写到第七年会自动多一张。

[友链](http://127.0.0.1:4391/friends/)的名单在 [friends.rs](site/src/pages/friends.rs) 的 `FRIENDS` 里。添加站点时填写名称、地址（省略 `https://`）、简介和缩写。点 Copy site details 可复制本站信息，也可以展开 Site details 手动复制。

## 植物园

直接打开[今天的温室](http://127.0.0.1:4391/garden/)，或者看看 [2026 年 11 月 7 日的月光仙人掌](http://127.0.0.1:4391/garden/?date=2026-11-07)。点窗边的小访客读便签，点 Save plant 把这一天收进窗台。收藏和印章保存在当前浏览器中。

温室的插画、样式和日期规则沿用 [Daily Green](https://github.com/QwQBiG/daily-green) 的设计，见 [MIT 许可](docs/daily-green-LICENSE.txt)。每日提交和审阅仍由原仓库处理。

## 全站搜索

打开[搜索](http://127.0.0.1:4391/search/)，点一个系列名，或者输入 `Ｃ＋＋`、`Rust 基础`、`半瓶子醋`。搜索范围包括标题、系列、标签、简介和诗摘。几个词可以分散在不同字段里。读完作品后点浏览器后退，回到刚才的结果和阅读位置。

## 翻诗集

[诗集](http://127.0.0.1:4391/poetry/)收录 110 篇作品。可以先选[体裁](http://127.0.0.1:4391/poetry/genres/词/)，再输入题名或卡片上的诗句。试试搜「半瓶子醋」，按回车读《前言》，后退回到刚才的结果。《前言》在诗集置顶，在[日历](http://127.0.0.1:4391/calendar/#2023-10-01)里仍属于 2023 年 10 月 1 日。

## 阅读技术文章

[系列](http://127.0.0.1:4391/series/)有两个阅读入口。Start here 从第一章开始，Latest 打开最近发布的一篇。如果两篇是同一篇，只显示第一个入口。[归档](http://127.0.0.1:4391/archives/)只收录技术文章，点日期可以在日历里查看当天的全部作品。

在[标签](http://127.0.0.1:4391/tags/)里输入 `C++`，回车会打开这个标签下的文章列表。后退时保留刚才输入的内容。标签页收录技术文章和诗歌，首页热门标签只统计技术文章。

打开[文章列表](http://127.0.0.1:4391/cs/)，试试在 [Rust 与 Axum](http://127.0.0.1:4391/cs/posts/rustseries/rustbasics/) 的代码里找 `cargo`，或在 [C++ 系列](http://127.0.0.1:4391/cs/posts/cppseries/) 连续切换文章再后退。正文、代码、目录和系列链接都在静态 HTML 里。浏览器加载阅读模块后，可以折叠代码、搜索和放大图表。

技术文章可以直接写 Markdown 表格和 `$…$`。需要居中展示的公式用 `$$…$$` 单独成段，前后各留一个空行。表格和长公式可以在原处横向滑动。可打开 [IP 数据报格式](http://127.0.0.1:4391/cs/posts/linuxnetwork/hm01basicconcepts/#17-ip-数据报格式) 查看协议字段。加入新类型的手写 HTML 时，先核对[允许的排版结构](site/src/markdown/markup.rs)。

平常读文章时，滚到[评论区](http://127.0.0.1:4391/cs/posts/webcommentssection/#waline)附近才会下载评论模块。直接打开评论链接时会提前加载，自动展开对应的回复页。每页有 8 条一级评论，每条下面的回复每页显示 5 条。点引用可以跳到对方那条留言。

读者可以在 Waline 的登录页完成登录，再回到文章里发言、回复或附图。手机上点输入框会展开底部编辑器。文字草稿按文章和回复对象分开保存在当前标签页，图片刷新后需重新选择。

**本地预览连接原站 Waline 服务。** 发表评论和点赞会影响线上数据。做写入回归时请拦截请求并使用模拟响应，具体场景见[验证记录](docs/verification.md)。

## 致谢

感谢 [Apache Asyncband](https://github.com/apache/asyncband) 和 [FastLabs](https://github.com/fast) 的维护者与贡献者。Asyncband 用于画廊调度、阅读与评论请求合并和计时器状态同步。FastLabs 的 Hashcrew、Bases、Fastrace 和 BSize 用于资源版本、启动模块编码、构建计时和体积报告。具体用法见[架构说明](docs/architecture.md)。

## 资源与许可

页面沿用[原站](https://github.com/QwQBiG/QwQBiG.github.io)的设计、图片和音频。[原站与样式许可](docs/licenses/)及[字体来源和许可](static/fonts/licenses/)随仓库保留。
