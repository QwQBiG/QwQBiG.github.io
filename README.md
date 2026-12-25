# QwQBiG's World

[![GitHub Pages 发布状态][pages-status]](https://github.com/QwQBiG/QwQBiG.github.io/actions/workflows/deploy.yml)
[![Rust 工具链][rust-version]](https://github.com/rust-lang/rust)
[![Dioxus 版本][dioxus-version]](https://github.com/DioxusLabs/dioxus)
[![Asyncband 版本][asyncband-version]](https://github.com/apache/asyncband)
[![wasm-bindgen 版本][bindgen-version]](https://github.com/wasm-bindgen/wasm-bindgen)

我是 iqwqi。我把写程序时碰到的问题记在这里，也把这些年写的诗收进了《随吐集》。

**[逛逛首页](https://iqwqi.win/)** · [归档](https://iqwqi.win/archives/) · [搜索](https://iqwqi.win/search/) · [RSS](https://iqwqi.win/rss.xml) · [关于我](https://iqwqi.win/about/)

主站暂时打不开时，也可以直接在 GitHub 读[计算机笔记](src/content/cs/posts/)和[《随吐集》](src/content/poetry/posts/)。

<a href="https://iqwqi.win/">
  <picture>
    <source media="(max-width: 600px) and (prefers-reduced-motion: no-preference)" srcset=".github/media/homepage-mobile-motion.webp">
    <source media="(max-width: 600px)" srcset=".github/media/homepage-mobile.webp">
    <source media="(max-resolution: 1.5dppx) and (prefers-reduced-motion: no-preference)" srcset=".github/media/homepage-desktop-motion-1x.webp">
    <source media="(prefers-reduced-motion: no-preference)" srcset=".github/media/homepage-desktop-motion.webp">
    <img src=".github/media/homepage-desktop.webp" alt="博客首页的欢迎卡片、圆形人物肖像和音乐播放器">
  </picture>
</a>

## 从这里读起

| 栏目 | 推荐 |
| --- | --- |
| [计算机笔记](https://iqwqi.win/cs/) | [给 ESP32 点灯](https://iqwqi.win/cs/posts/embeddedseries/q26han01/) · [Rust 基础](https://iqwqi.win/cs/posts/rustseries/rustbasics/) · [弦歌册](https://iqwqi.win/cs/posts/xiangece/) · [全部系列](https://iqwqi.win/series/) |
| [随吐集](https://iqwqi.win/poetry/) | [前言](https://iqwqi.win/poetry/posts/folder-01/st000_前言/) · [儿时的纸船](https://iqwqi.win/poetry/posts/folder-02/st021_儿时的纸船/) · [四季阅读日历](https://iqwqi.win/calendar/) |
| [项目](https://iqwqi.win/projects/) | [弦歌册](https://iqwqi.win/projects/xiangece/) · [Daily Green](https://iqwqi.win/projects/garden/) · [以太汽车](https://iqwqi.win/projects/car-sales/) |
| 其他去处 | [画廊](https://iqwqi.win/gallery/) · [计时器](https://iqwqi.win/timer/) · [植物园](https://iqwqi.win/garden/) · [友链](https://iqwqi.win/friends/) |

[全部标签](https://iqwqi.win/tags/) · [C++](https://iqwqi.win/tags/c%2B%2B/) · [Rust](https://iqwqi.win/tags/rust/) · [Linux](https://iqwqi.win/tags/linux/) · [算法](https://iqwqi.win/tags/算法/) · [数据库](https://iqwqi.win/tags/数据库/) · [嵌入式](https://iqwqi.win/tags/嵌入式/) · [古体诗](https://iqwqi.win/tags/古体诗/) · [现代诗](https://iqwqi.win/tags/现代诗/)

## 本地预览

[站点生成器](site/src/)用 [Rust](https://rust-lang.org/) 和 [Dioxus](https://dioxuslabs.com/) 将 Markdown 渲染为静态 HTML。[浏览器模块](web/)编译为 WebAssembly，由 [wasm-bindgen](https://wasm-bindgen.github.io/wasm-bindgen/) 生成绑定。

安装 [rustup](https://rustup.rs/) 后，在仓库根目录运行以下命令。

```sh
bindgen=$(awk -F'"' '/^wasm-bindgen =/ {sub(/^=/, "", $2); print $2}' Cargo.toml)
cargo install wasm-bindgen-cli --version "$bindgen" --locked
cargo install static-web-server --version 2.44.4 --locked
./preview.sh
```

打开 [127.0.0.1:4391](http://127.0.0.1:4391/)。修改后在另一个终端运行 `./build.sh`，刷新即可。**预览连接线上 Waline，评论、点赞和审核会影响真实数据。**

[Cargo 依赖与版本](Cargo.lock) · [工具链与依赖升级](CONTRIBUTING.md#version-updates)

## 写作与发布

在[技术笔记](src/content/cs/posts/)或[诗集](src/content/poetry/posts/)中添加 Markdown。系列目录可参考 [Rust 系列](src/content/cs/posts/RustSeries/index.md)，诗摘和置顶可参考[《前言》](src/content/poetry/posts/folder-01/ST000_前言.md)。

```yaml
---
title: 串口调试笔记
date: 2026-01-21T10:00:00+08:00
tags: [嵌入式, ESP32]
draft: true
---
```

- 发布前移除 `draft: true`。`hidden: true` 允许通过链接阅读，文章不进入列表和搜索。提交到公开仓库的源文件始终可见。
- 插图放在 `static/images/`，用 `/images/文件名` 引用。公式用 `$…$` 或 `$$…$$`，图表用 `mermaid` 代码块。
- 合入 `main` 后由 [GitHub Pages](https://github.com/QwQBiG/QwQBiG.github.io/actions/workflows/deploy.yml) 自动发布。请保留已发表文章的路径，确保旧链接和评论仍然可用。检查命令和构建清理见[贡献指南](CONTRIBUTING.md)。

## 致谢与许可

感谢 [Apache Asyncband](https://github.com/apache/asyncband) 和 [FastLabs](https://github.com/fast) 的维护者与贡献者。Asyncband 协调阅读、评论、画廊和计时器的异步任务。构建时用 Hashcrew 标记资源版本、Bases 编码模块，性能测量使用 Fastrace 和 BSize。

本站原创源码采用 [Apache License 2.0](LICENSE)。文章、诗歌、图片和音乐等内容的权利归各自作者或权利人所有。另见[版权说明](NOTICE)、[字体许可](static/fonts/licenses/)和[第三方许可](static/licenses/)。

[pages-status]: https://img.shields.io/github/actions/workflow/status/QwQBiG/QwQBiG.github.io/deploy.yml?branch=main&label=Pages&labelColor=39364D
[rust-version]: https://img.shields.io/badge/dynamic/toml?url=https://raw.githubusercontent.com/QwQBiG/QwQBiG.github.io/main/rust-toolchain.toml&query=$.toolchain.channel&label=Rust&labelColor=39364D&color=B74C32
[dioxus-version]: https://img.shields.io/badge/dynamic/toml?url=https://raw.githubusercontent.com/QwQBiG/QwQBiG.github.io/main/site/Cargo.toml&query=$.dependencies.dioxus.version&label=Dioxus&labelColor=39364D&color=B23D78
[asyncband-version]: https://img.shields.io/badge/dynamic/toml?url=https://raw.githubusercontent.com/QwQBiG/QwQBiG.github.io/main/Cargo.toml&query=$.workspace.dependencies.asyncband&label=Asyncband&labelColor=39364D&color=6551BC
[bindgen-version]: https://img.shields.io/badge/dynamic/toml?url=https://raw.githubusercontent.com/QwQBiG/QwQBiG.github.io/main/Cargo.toml&query=$.workspace.dependencies.wasm-bindgen&label=wasm-bindgen&labelColor=39364D&color=246C89
