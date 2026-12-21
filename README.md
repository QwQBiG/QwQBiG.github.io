# MyWeb-Rust

我在这里用 Rust 逐页重写[我的博客](https://iqwqi.win/)。现在可以从首页点 Posts 看技术文章，按系列、标签和月份找文章，点 Poetry 翻诗集，用 Search 搜索文章和诗歌，点时钟打开计时器，点照片进入画廊，也可以从日历翻到某一天的作品。点导航卡片上的头像可以看历年作品，点 Friends 进入友链。

[手机长图](docs/mobile.png) · [架构与迁移顺序](ARCHITECTURE.md) · [双端验证](docs/verification.md) · [技术选型与实验](docs/library-review.md) · [贡献指南](CONTRIBUTING.md)

![桌面首页，中央立绘周围是导航、日历、最新文章和音乐播放器](docs/desktop.png)

## 本地预览

Dioxus 在构建时生成静态 HTML。首页的[启动模块](startup/src/lib.rs)随文档一起送到浏览器，主模块还在下载时就能播放音乐、记住立绘点击和切换日历月份。页面交互都用 Rust 编写，构建时会生成浏览器加载 WebAssembly 用的 JavaScript。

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
| `./preview.sh` | 构建并启动本地预览 |

每条命令都会在构建结束后清理自己的临时文件。下次编译会花更多时间。静态托管只需要 `dist/`，从域名根路径提供文件，并支持 `application/wasm`、压缩和音频分段请求。

## 四季阅读日历

点首页月历里的日期，或直接打开[同一天的九篇文章](http://127.0.0.1:4391/calendar/#2026-03-05)。点月份可以跳到其他年份，按方向键逐日或逐周移动。手机上左右滑动下方的阅读栏就能换篇，读完返回会停在原来的位置。

[日历](http://127.0.0.1:4391/calendar/)跟随本地日期。当天没有新作时，先看往年同日的作品，再从[公开诗摘](site/poems.yaml)里选一句。点诗题就能读到全文。

## 画廊

打开[画廊](http://127.0.0.1:4391/gallery/)，七张照片会从中心依次展开。拖动照片后，同一浏览器下次会把它送回你摆好的位置。点击照片放大，左右滑动或按方向键翻页，按 Esc 关闭。系统开启“减少动态效果”时会直接显示照片墙。

[图片清单](static/generated/gallery/manifest.json)和各尺寸的 AVIF、WebP 已随仓库保存。更新图片时请一起更新清单和对应文件，保留原照片的 `id`，旧布局才能继续使用。

## 个人页与友链

在 [About](http://127.0.0.1:4391/about/) 里，每一圈代表一年，每道刻线对应一篇文章或一首诗。点圆环或下方的年份就能换年。点 View works 翻到当年的作品，复制地址栏里的链接可以分享[某一年](http://127.0.0.1:4391/about/#year-2023)。每张唱片最多六年，写到第七年会自动多一张。

[友链](http://127.0.0.1:4391/friends/)的名单在 [friends.rs](site/src/friends.rs) 的 `FRIENDS` 里。添加站点时填写名称、地址（省略 `https://`）、简介和缩写。点 Copy site details 可复制本站信息，也可以展开 Site details 手动复制。

## 植物园

直接打开[今天的温室](http://127.0.0.1:4391/garden/)，或者看看 [2026 年 11 月 7 日的月光仙人掌](http://127.0.0.1:4391/garden/?date=2026-11-07)。点窗边的小访客读便签，点 Save plant 把这一天收进窗台。收藏和印章保存在当前浏览器中。

温室的插画、样式和日期规则沿用 [Daily Green](https://github.com/QwQBiG/daily-green) 的设计，见 [MIT 许可](docs/daily-green-LICENSE.txt)。每日提交和审阅仍由原仓库处理。

## 全站搜索

打开[搜索](http://127.0.0.1:4391/search/)，点一个系列名，或者输入 `Ｃ＋＋`、`Rust 基础`、`半瓶子醋`。搜索范围包括标题、系列、标签、简介和诗摘。几个词可以分散在不同字段里。读完作品后点浏览器后退，回到刚才的结果和阅读位置。

## 翻诗集

[诗集](http://127.0.0.1:4391/poetry/)收录 110 篇作品。可以先选[体裁](http://127.0.0.1:4391/poetry/genres/词/)，再输入题名或卡片上的诗句。试试搜「半瓶子醋」，按回车读《前言》，后退回到刚才的结果。《前言》在诗集置顶，在[日历](http://127.0.0.1:4391/calendar/#2023-10-01)里仍属于 2023 年 10 月 1 日。

默认构建从[诗歌索引](site/poems.yaml)和[公开正文](site/poems/)生成静态页面。刷新快照只会更新索引。添加正文时，按解码后的作品路径保存 Markdown，例如 [folder-01/st000_前言.md](site/poems/folder-01/st000_前言.md)，文件里只放正文。尚未收录正文的作品会链接到原站。使用下方的 `CONTENT_DIR` 构建时，元数据和正文都来自指定目录。

## 阅读技术文章

[系列](http://127.0.0.1:4391/series/)有两个阅读入口。Start here 从第一章开始，Latest 打开最近发布的一篇。如果两篇是同一篇，只显示第一个入口。[归档](http://127.0.0.1:4391/archives/)只收录技术文章，点日期可以在日历里查看当天的全部作品。

在[标签](http://127.0.0.1:4391/tags/)里输入 \`C++\`，回车会打开这个标签下的文章列表。后退时保留刚才输入的内容。标签页收录技术文章和诗歌，首页热门标签只统计技术文章。

打开[文章列表](http://127.0.0.1:4391/cs/)，试试在 [Rust 与 Axum](http://127.0.0.1:4391/cs/posts/rustseries/rustbasics/) 的代码里找 `cargo`，或在 [C++ 系列](http://127.0.0.1:4391/cs/posts/cppseries/) 连续切换文章再后退。正文、代码、目录和系列链接都在静态 HTML 里。浏览器加载阅读模块后，可以折叠代码、搜索和放大图表。

技术文章可以直接写 Markdown 表格和 `$…$`。需要居中展示的公式用 `$$…$$` 单独成段，前后各留一个空行。表格和长公式可以在原处横向滑动。使用完整内容构建时，可打开 [IP 数据报格式](http://127.0.0.1:4391/cs/posts/linuxnetwork/hm01basicconcepts/#17-ip-数据报格式) 查看协议字段。加入新类型的手写 HTML 时，先核对[允许的排版结构](site/src/markdown/markup.rs)。

平常读文章时，滚到[评论区](http://127.0.0.1:4391/cs/posts/webcommentssection/#waline)附近才会下载评论模块。直接打开评论链接时会提前加载，自动展开对应的回复页。每页有 8 条一级评论，每条下面的回复每页显示 5 条。点引用可以跳到对方那条留言。

读者可以在 Waline 的登录页完成登录，再回到文章里发言、回复或附图。手机上点输入框会展开底部编辑器。文字草稿按文章和回复对象分开保存在当前标签页，图片刷新后需重新选择。

**本地预览连接原站 Waline 服务。** 发表评论和点赞会影响线上数据。做写入回归时请拦截请求并使用模拟响应，具体场景见[验证记录](docs/verification.md)。

默认构建使用[公开索引](site/reading.yaml)和 [15 份 Markdown 样本](site/samples/)，可以在本机打开全部 8 个系列目录和 7 篇技术文章。其余 36 篇技术文章的链接会打开原站。要在本机阅读全部 51 页，把原站仓库放在旁边，按下面的第一条命令构建。已有预览服务会直接读到新页面。

## 更新公开数据

默认读取 [site/home.yaml](site/home.yaml)，里面只有公开统计、热门标签和最新作品摘要。要使用本地 Markdown，请把 `CONTENT_DIR` 指向包含 `cs/` 和 `poetry/` 的目录。

```sh
# 仅预览这份内容
CONTENT_DIR=../MyWeb/src/content ./build.sh

# 更新公开快照，提交前核对差异
CONTENT_DIR=../MyWeb/src/content ./build.sh snapshot
git diff -- site/home.yaml site/reading.yaml site/poems.yaml
```

## 致谢

感谢 [Apache Asyncband](https://github.com/apache/asyncband) 和 [FastLabs](https://github.com/fast) 的维护者与贡献者。

## 资源与许可

页面沿用[原站](https://github.com/QwQBiG/QwQBiG.github.io)的设计、图片和音频。[原站与样式许可](docs/licenses/)及[字体来源和许可](static/fonts/licenses/)随仓库保留。
