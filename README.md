# MyWeb-Rust

我在这里用 Rust 逐页重写[我的博客](https://iqwqi.win/)。目前可以独立构建首页，文章、诗歌和其他链接仍然打开原站。

[手机长图](docs/mobile.png) · [架构与迁移顺序](ARCHITECTURE.md) · [首页实测](docs/verification.md) · [技术选型与实验](docs/library-review.md) · [贡献指南](CONTRIBUTING.md)

![桌面首页，中央立绘周围是导航、日历、最新文章和音乐播放器](docs/desktop.png)

## 运行首页

构建时，Dioxus 把首页渲染成静态 HTML。页面打开后，Rust 编译出的 WebAssembly 接管播放器、立绘、时钟和日历。下载期间的第一次点击暂由一小段[启动脚本](site/src/boot.js)处理。

使用 Rust 1.100.1 和下列工具即可复现本地构建。无需 Node.js 或原站仓库。安装 Binaryen 后，脚本会自动调用 `wasm-opt` 压缩 WASM。

```sh
rustup target add wasm32-unknown-unknown
rustup component add rustfmt clippy
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo install static-web-server --version 2.44.4 --locked
./preview.sh
```

打开 [127.0.0.1:4391](http://127.0.0.1:4391/)。端口被占用时可用 `PORT=4393 ./preview.sh`。预览服务运行时，修改代码后执行 `./build.sh`，刷新页面即可。

| 命令 | 用途 |
| --- | --- |
| `./build.sh` | 构建静态站点到 `dist/` |
| `./build.sh check` | 检查格式、运行原生和 WASM 目标的 Clippy、测试并构建 |
| `./preview.sh` | 构建并启动本地预览 |

每条命令都会在构建结束后清理自己的临时文件。下次编译会花更多时间。静态托管只需要 `dist/`，从域名根路径提供文件，并支持 `application/wasm`、压缩和音频分段请求。

## 更新首页数据

默认读取 [site/home.yaml](site/home.yaml)，里面只有公开统计、热门标签和最新作品摘要。要使用本地 Markdown，请把 `CONTENT_DIR` 指向包含 `cs/` 和 `poetry/` 的目录。

```sh
# 仅预览这份内容
CONTENT_DIR=../MyWeb/src/content ./build.sh

# 更新公开快照，提交前核对差异
CONTENT_DIR=../MyWeb/src/content ./build.sh snapshot
git diff -- site/home.yaml
```

## 致谢

感谢 [Apache Asyncband](https://github.com/apache/asyncband) 社区在我提交的 [`completion`](https://github.com/apache/asyncband/pull/240) 和 [`watch`](https://github.com/apache/asyncband/pull/233) 两个 PR 里的讨论和审阅。这次重写博客，画廊会用 `completion` 让预热和放大预览共享同一次高清图解码，计时器会用 `watch` 让表盘和数字同步更新。

也感谢 [FastLabs](https://github.com/fast) 的维护者和贡献者。[Rust Style](https://github.com/fast/rust-style) 中用可控时钟测试异步行为的建议，已经写进了本项目的[贡献指南](CONTRIBUTING.md)。后续会用 [Hashcrew](https://github.com/fast/hashcrew) 给 JS 和 WASM 生成统一的版本号，用 [Fastrace](https://github.com/fast/fastrace) 找出全站构建中最耗时的步骤。

## 资源与许可

首页沿用[原站](https://github.com/QwQBiG/QwQBiG.github.io)的设计、图片和音频。[原站与样式许可](docs/licenses/)及[字体来源和许可](static/fonts/licenses/)随仓库保留。
