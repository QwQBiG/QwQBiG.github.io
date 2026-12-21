# Rust 技术选型与实验

迁移采用 [Apache Asyncband](https://github.com/apache/asyncband/tree/v0.8.1) 协调浏览器中的异步任务，采用 [FastLabs](https://github.com/fast) 的 Hashcrew 和 Fastrace 处理构建期的资源版本与耗时分析。各库随对应模块接入。[架构文档](architecture.md)列出分工和迁移顺序。

下文以 [Rust 首页](https://github.com/QwQBiG/MyWeb-Rust/tree/5cf1d69) 和 [Astro 原站](https://github.com/QwQBiG/QwQBiG.github.io/tree/0c220e6) 为对照。隔离实验只验证了库的行为，实际加载速度要等页面接入后再测。

## Markdown 里的新图怎么处理

先把两篇网络笔记中的 12 个 Mermaid 代码块原样交给两个 Rust 库，分别关闭默认功能，用原生调试构建导出 SVG。原文有一处重复，共 11 张不同的图。

| 候选库 | 这组输入的结果 | 取舍 |
| --- | --- | --- |
| [mmdflux 2.6.1](https://docs.rs/mmdflux/2.6.1/mmdflux/) | 12 个图块均输出 SVG，另测中文流程图、时序图、类图、状态图通过 | 采用。能读取解析器警告，仍需额外检查未闭合的子图和点击指令 |
| [mermaid-rs-renderer 0.3.1](https://docs.rs/mermaid-rs-renderer/0.3.1/mermaid_rs_renderer/) | 两个复杂网络图触发布局断言 | 暂不采用。每次发布都要能够处理完整的文章集合 |

导出成功只能证明这批输入能生成文件。连线、布局和文字排版仍需目视检查。现有文章保留已校对的图片，源码变动后才重新排版。[图表模块](../site/src/figures.rs)将解析警告转为构建错误，再用 [roxmltree](https://docs.rs/roxmltree/) 检查 SVG 元素、属性、文字和画布尺寸。读者可以直接打开 SVG，因此不允许脚本、外部链接或嵌入 HTML。

用 FastLabs 的 [Hashcrew](https://github.com/fast/hashcrew) 分别识别已校对的源码和新文件的最终字节。相同输出共用一个 URL，图像改变后换新 URL。生成过程只读本地 Markdown，在原生构建端同步执行。浏览器沿用现有的图像加载和缩放逻辑，不再引入渲染运行时或新的异步任务。

## 画廊的两条预热链为何会变成七个任务

[入场逻辑](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/gallery-entrance.ts#L13-L59)正常时由两个循环按顺序预热高清图。缩略图失败时，每个失败回调都会直接启动高清图。等待 1,600 ms 后，计时器还会为所有未就绪的卡片启动高清图。这两条补救路径都绕开了正常队列。

用原站清单中的七张图调用原函数，模拟图片元素和时钟，让所有高清图的解码保持等待。统计点击前已经设置高清图地址并调用解码的元素数。

| 模拟条件 | 高清图任务数 |
| --- | ---: |
| 缩略图全部就绪 | 2 |
| 缩略图都未完成，触发超时 | 7 |
| 缩略图全部失败 | 7 |

这是脚本层的任务数。浏览器如何调度网络和解码、真机上多久能看清图片，仍须单独测量。原站[已经共享同一图片的解码结果](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/gallery-images.ts#L33-L81)，迁移时应保留。

[Rust 版调度器](../web/gallery/src/images.rs)已接入同一批图片。拦住高清图的响应，分别让缩略图正常加载、超时或全部失败，点击前都只有两张高清图开始请求。点击第七张时，它可以马上发起请求。实测条件见[画廊验证](verification.md#画廊)。

### Rust 版的调度规则

1. 首屏缩略图和入场动效照常开始。正常预热、失败补图和超时补图共用两个后台名额。优先补没有任何可用画面的卡片。先向 [Semaphore](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/semaphore/mod.rs#L201-L213) 申请许可，再设置 `srcset` 和 `src`，在解码结束或失败后释放。为卡死的任务安排超时与清理。
2. 读者点开的图片直接启动，或提升已启动请求的优先级。若任务仍在排队，取消它的排队项，再启动主动请求。避免等待同一个先进先出队列。保留可见缩略图，高清图解码成功后再切换。
3. 同一图片节点的每次选图对应一个 [Completion](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/completion/mod.rs#L18-L29)。入场、预热和放大都能读取同一次解码结果。失败、发布者退出或旋转屏幕后 `currentSrc` 改变时，允许下一次尝试。旧任务不得覆盖新图。
4. 页面退出时清理等待者和监听器。释放 Rust 许可不会自动中断浏览器请求。对可取消的 fetch 使用 `AbortController`，对已启动的图片解码核对节点和代际再写回。分别观察队列长度、仍在下载的请求和解码任务。

**验收方法**　固定图片、动效、缓存和网络条件，在桌面、Android 与 iOS Safari 对比原站和 Asyncband 版。覆盖首张图卡住、七张图超时、连续点开末图、旋转和离开再返回。记录首张可见时间、点击到高清显示的中位数和 p95、重复请求、峰值内存和压缩后的 WASM 大小。复现七张图超时的场景时，最多同时运行两个后台补图任务。点击队尾图片应立即发起请求或复用已有请求。

## 让缓存跟随文件变化

**音频**　[原站](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/components/widgets/MusicWidget.astro#L6-L17)对每种编码分别计算 SHA-256，取十六进制前 12 位。[Rust 首页](../site/src/pages/home/widgets.rs)暂时手写这两个值。实算 MP3 为 `e2b3de65066e`，AAC 为 `c1872a1531e4`，目前均匹配。以后同名换歌若漏改版本，[播放器](../web/home/src/music.rs)仍可能读到旧缓存。迁移时在原生构建阶段按原规则生成，验证未改的格式仍命中缓存、只更新一种格式时只变一个 URL。

**模块**　[静态构建端](../site/src/assets.rs)用 [Hashcrew](https://github.com/fast/hashcrew/tree/v0.3.0) 的 `Xxh3_128` 依次读取绑定文件和 WASM 的名称、长度和最终字节。任一文件改变，两者的 URL 一起切换到 `/pkg/<version>/`。阅读、评论、搜索独立计算版本，再把三者的联合版本写入文档。切换页面时，如目标文档版本不同，浏览器重新载入整页。首次从合并版本升级时，保留上一版的可选资源供旧标签页使用。

首页与画廊的启动模块使用 [Bases](https://github.com/fast/bases) 直接向目标字符串追加标准 Base64。和旧实现相比，省去了中间编码字符串和替换时复制整个脚本的步骤。两页产物已按字节比对。

连续构建复用 dist 时，每页保留当前和上一个版本。新建工作区不会自动带回旧文件，正式部署前需单独验证旧 HTML。构建测试覆盖重复输入、单独修改 JS 或 WASM、旧文件清理和无关文件保护。

## 文章导航与评论读取

文章预取与点击导航同时读取同一资源时，用 [singleflight::Group::work](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/singleflight/mod.rs#L18-L43) 共享结果。请求完成后由原有缓存策略决定是否复用。快速切换文章时，只有当前页面可以更新视图。

评论列表单独分组。请求键包含服务、原路径、分页、排序、登录状态版本和数据版本。共享解析后的 `Result<JsValue, String>`，让等待者收到相同的失败结果，重试交给用户。沿用[原站的请求限时思路](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/waline-api.ts#L19-L67)。请求在 12 秒后超时。单个视图离开时，其他等待者仍能收到结果。发布、点赞和审核始终独立执行。

验收时分别模拟预取后立即点击、连续切换三篇文章、切换排序和退出登录。核对同键并发读取只发一次，旧响应无法覆盖新页面，不同身份之间不共享结果。

## 计时器与播放器

[计时器](../web/timer/src/lib.rs)使用 [watch](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/watch/mod.rs#L18-L39) 在同一页面内分发最新状态。控件订阅模式、截止时间和暂停状态，表盘每次刷新按当前时间计算数字。[播放器](../web/home/src/music/playback.rs)只有一个音频元素负责播放。保留原生媒体事件，用操作序号识别过期的播放结果，避免在用户手势和播放之间增加异步等待。

`watch` 会合并中间更新。每次点击和到点提示单独处理，播放仍在用户手势中启动。计时器保留[单调时钟和恢复逻辑](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/focus-timer.ts#L33-L45)、`iqwqi.focus-timer.v1` 和跨标签页存储事件。浏览器继续使用原生时钟。[Fastant](https://github.com/fast/fastant/blob/08e79814d392d4f5c2cd7662ce1485f57f684db5/src/lib.rs#L49-L82) 的硬件计数器加速仅适用于 Linux x86 系列平台。

验收时连续暂停、恢复并切换模式，检查各视图最终一致。后台到点后回到前台，提示只触发一次。延迟 WASM 下载时，播放器仍需响应第一次点击。

## 原生构建诊断

在 `site` 中将 [Fastrace](https://github.com/fast/fastrace) 设为可选依赖，默认关闭。执行 `./build.sh bench` 时记录解析、代码高亮、公式、图表、CSS、页面渲染和索引，进程退出前刷新记录。[BSize](https://github.com/fast/bsize) 统计当前各模块的未压缩大小，不包含上版备份。编译与复制资源单独计时。每轮启动新的原生渲染进程，输出随临时目录清理。嵌套阶段的累计耗时会重叠，整个生成过程看 site 一行。

## 隔离实验记录

- Rust 1.100.1，目标 `wasm32-unknown-unknown`，使用 [Asyncband 0.8.1](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/Cargo.toml#L44-L76) 的四个功能。在 Node 22.23.2 的 WebAssembly 引擎中用三个键重复手动轮询。两个许可下七个申请先通过两个，释放一个后下一个通过。两个等待者与后来的观察者读到同一结果，发布者提前退出可被观察。连续发布两个状态后读到末值。同键重叠计算只执行一次，完成后再调用会重算，取消和失败后等待者可以接手。实验未覆盖浏览器事件循环、网络与真实设备。
- 用 Hashcrew 的 `xxh3_128` 对首页最终 JS 和 WASM 做小样本测试。固定前缀 `home-pkg-v1`，依次加入各文件的 64 位小端长度和字节。重复输入得到相同值，分别翻转任一文件首字节的最低位均改变结果。只修改内存副本。该实验验证版本联动，未比较哈希速度。
