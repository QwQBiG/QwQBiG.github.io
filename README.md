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
| [关于我](https://iqwqi.win/about/) | 这里有我的自我介绍和其他账号。[友链](https://iqwqi.win/friends/)也有单独的一页。 |

**按标签读**　[C++](https://iqwqi.win/tags/c%2B%2B/) · [Rust](https://iqwqi.win/tags/rust/) · [Linux](https://iqwqi.win/tags/linux/) · [算法](https://iqwqi.win/tags/算法/) · [数据库](https://iqwqi.win/tags/数据库/) · [嵌入式](https://iqwqi.win/tags/嵌入式/) · [古体诗](https://iqwqi.win/tags/古体诗/) · [现代诗](https://iqwqi.win/tags/现代诗/) · [查找更多标签](https://iqwqi.win/tags/)

## 本地运行

网站用 Astro 生成静态页面，样式主要用 Tailwind CSS，评论用 Waline。部署环境使用 Node.js 22，本地推荐同一主版本的最新补丁版。

```bash
git clone https://github.com/QwQBiG/QwQBiG.github.io.git
cd QwQBiG.github.io
npm ci
npm run dev
```

浏览器打开 `http://localhost:4321` 就能预览。改动 Markdown 文件后，开发服务器会自动更新页面。

## 写文章

技术文章放在 [src/content/cs/posts/](src/content/cs/posts/)，诗文放在 [src/content/poetry/posts/](src/content/poetry/posts/)。新建一个 Markdown 文件，在开头填上标题和日期就可以动笔。

```yaml
---
title: 串口调试笔记
date: 2026-01-21
tags: [嵌入式, ESP32]
draft: true
---
```

草稿不会生成页面。写好后将 `draft` 改成 `false`，下次部署就会发布。想保留直达链接、从公开列表中隐藏文章时，用 `hidden: true`。技术文章可以用 `series` 加入已有合集，诗词可以用 `genre` 和 `mood` 标注体裁和主题。[完整字段定义](src/content/config.ts)

如果宽表格的第一列是简短的行名，可以在表格前后分别加上 `<div class="comparison-table">` 和 `</div>`，标签与表格之间各留一个空行，这样在手机上横滑时仍能看到行名。

想给诗集卡片选两行原文，可以在诗文的开头加上下面这个字段，卡片会保留分行。如果另外写了与标题不同的 `description`，卡片优先展示那段简介。

```yaml
excerpt: |-
  儿时的纸船驶入河塘，
  和着梅雨随苇荡，
```

## 构建与部署

```bash
npm test
npm run build
npm run preview
```

构建会优化图片、检查源码和生成页面中的 emoji，并把静态文件写入 `dist/`。推送到 `main` 后，GitHub Actions 会运行测试并发布到 GitHub Pages。[部署记录](https://github.com/QwQBiG/QwQBiG.github.io/actions/workflows/deploy.yml)

## 许可

[MIT 许可](LICENSE)仅适用于本站源码。文章、图片、音频等内容的权利归各自作者或权利人所有。
