# QwQBiG's World

我是 iqwqi。这个博客收着我的计算机学习笔记和自己做的小项目。写代码之外，我也写诗，陆陆续续攒成了一本《随吐集》。

**[打开博客](https://iqwqi.win/)** · [技术文章归档](https://iqwqi.win/archives/) · [站内搜索](https://iqwqi.win/search/) · [订阅 RSS](https://iqwqi.win/rss.xml)

<a href="https://iqwqi.win/">
  <picture>
    <source media="(max-width: 600px) and (prefers-reduced-motion: no-preference)" srcset=".github/media/homepage-mobile-motion.webp">
    <source media="(max-width: 600px)" srcset=".github/media/homepage-mobile.webp">
    <source media="(max-resolution: 1.5dppx) and (prefers-reduced-motion: no-preference)" srcset=".github/media/homepage-desktop-motion-1x.webp">
    <source media="(prefers-reduced-motion: no-preference)" srcset=".github/media/homepage-desktop-motion.webp">
    <img src=".github/media/homepage-desktop.webp" alt="博客首页的欢迎卡片、圆形人物肖像和音乐播放器">
  </picture>
</a>

## 在站里逛逛

| 栏目 | 可以从这里开始 |
| --- | --- |
| [计算机笔记](https://iqwqi.win/cs/) | 按时间翻全部笔记，也可以只看单篇或系列文章。[系列目录](https://iqwqi.win/series/)里有 C++、Rust、算法、数据库、Linux 网络、嵌入式和运维。想动手试试，可以从[给 ESP32 点灯](https://iqwqi.win/cs/posts/embeddedseries/q26han01/)读起。 |
| 找一篇旧笔记 | 记得系列名，可以在[搜索页](https://iqwqi.win/search/)直接点选。只记得大概时间，就去[归档](https://iqwqi.win/archives/)选年月，点日期还能打开那天的日历。 |
| 个人项目 | [弦歌册](https://iqwqi.win/cs/posts/xiangece/)是我做的校园事项助手，用来查课表、记待办，也能回听课堂录音。 |
| [诗词和随笔](https://iqwqi.win/poetry/) | 我在[《随吐集》前言](https://iqwqi.win/poetry/posts/folder-01/st000_前言/)里写了集名的来历。想直接读一首，可以翻[《儿时的纸船》](https://iqwqi.win/poetry/posts/folder-02/st021_儿时的纸船/)。忘了诗题也没关系，列表里摘录的诗句也能搜。 |
| [日历](https://iqwqi.win/calendar/) | 同一天写了好几篇，可以左右滑着翻，读完返回还停在刚才那篇。当天没更新，就翻翻往年这一天的作品，或者读一句诗。 |
| [计时器](https://iqwqi.win/timer/) | 点首页时钟可以倒计时、正计时，或者用精确到毫秒的秒表。计时中途回到首页，再点时钟就能接着看。 |
| [画廊](https://iqwqi.win/gallery/) | 照片从画面中心一张张展开。可以点开看大图，也可以拖动相框，同一浏览器下次打开时还会记得位置。 |
| [植物园](https://iqwqi.win/garden/) | 看看今天温室里长出了什么，给植物浇水，把喜欢的那株收进窗台。 |
| [关于我](https://iqwqi.win/about/) | 点唱片上的圆环，按年份翻看我写过的文章和诗。[友链](https://iqwqi.win/friends/)也有单独的一页。 |

**按标签读**　[C++](https://iqwqi.win/tags/c%2B%2B/) · [Rust](https://iqwqi.win/tags/rust/) · [Linux](https://iqwqi.win/tags/linux/) · [算法](https://iqwqi.win/tags/算法/) · [数据库](https://iqwqi.win/tags/数据库/) · [嵌入式](https://iqwqi.win/tags/嵌入式/) · [古体诗](https://iqwqi.win/tags/古体诗/) · [现代诗](https://iqwqi.win/tags/现代诗/) · [查找更多标签](https://iqwqi.win/tags/)

## 本地运行

[站点生成器](site/src/)用 Rust 和 Dioxus 把 Markdown 渲染成静态 HTML。[浏览器模块](web/)用 WebAssembly 接管交互，构建时由 wasm-bindgen 生成 JavaScript 绑定。构建站点无需安装 Node.js。

安装 [rustup](https://rustup.rs/) 后，在仓库根目录执行以下命令。[工具链配置](rust-toolchain.toml)会指定 Rust 版本和 WebAssembly 目标。

```sh
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo install static-web-server --version 2.44.4 --locked
./preview.sh
```

打开 [127.0.0.1:4391](http://127.0.0.1:4391/)。修改后在另一个终端运行 `./build.sh`，刷新页面即可。端口被占用时可以用 `PORT=4393 ./preview.sh`。已有本地构建目录时，请先把旧版生成的 `dist/` 移到仓库外。构建程序会拒绝覆盖无法识别的文件。

**本地预览连接线上 Waline 服务。** 发表评论、点赞或审核会影响真实数据。

## 写文章

在[技术笔记](src/content/cs/posts/)或[诗集](src/content/poetry/posts/)里新建 Markdown 文件。文件开头的日期决定了文章在首页、归档和日历中的位置。

```yaml
---
title: 串口调试笔记
date: 2026-01-21T10:00:00+08:00
tags: [嵌入式, ESP32]
draft: true
---
```

- 准备发布时去掉 `draft: true`。设为 `hidden: true` 的文章可以通过链接打开，但不会出现在公开列表和搜索结果里。仓库里的源文件始终公开。
- 系列文章可以参考 [Rust 系列](src/content/cs/posts/RustSeries/index.md)。诗歌的体裁、诗摘和置顶写法见[《前言》](src/content/poetry/posts/folder-01/ST000_前言.md)。
- 插图放在 `static/images/`，正文用 `![说明](/images/example.webp)` 引用。公式用 `$…$` 或 `$$…$$`，图表使用 `mermaid` 代码块。构建时会把支持的图表渲染成 SVG。
- 文章发表后请保留原路径。旧链接和 Waline 评论都依赖它。

## 构建与部署

| 命令 | 用途 |
| --- | --- |
| `./build.sh` | 构建到 `dist/`，成功后替换本地预览 |
| `./build.sh check` | 运行格式检查、Clippy、自动化测试并构建站点 |
| `./build.sh bench` | 测量三次页面生成耗时和资源体积，保留当前预览 |

[构建工具](tools/xtask/)为每次运行分配独立临时目录，结束时自动清理。开发规范和磁盘空间管理见[贡献指南](CONTRIBUTING.md)。

合入 `main` 后，[GitHub Actions](https://github.com/QwQBiG/QwQBiG.github.io/actions/workflows/deploy.yml) 从仓库里的文章、[静态资源](static/)和 Rust 源码构建站点，发布到 [iqwqi.win](https://iqwqi.win/)。

## 致谢与许可

感谢 [Apache Asyncband](https://github.com/apache/asyncband) 和 [FastLabs](https://github.com/fast) 的维护者与贡献者。画廊、阅读、评论和计时器使用 Asyncband 协调异步任务。构建端使用 FastLabs 的 Hashcrew、Bases、Fastrace 和 BSize 处理资源版本、模块编码、耗时和体积统计。

[MIT 许可](LICENSE)仅适用于本站源码。文章、图片、音频等内容的权利归各自作者或权利人所有。另见[字体](static/fonts/licenses/)、[样式](docs/licenses/tailwindcss.txt)和[植物园](docs/daily-green-LICENSE.txt)的许可。
