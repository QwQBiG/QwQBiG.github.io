# 画廊加载与静态资源版本

本次评审以 [Rust 首页](https://github.com/QwQBiG/MyWeb-Rust/tree/5cf1d69) 和 [Astro 原站](https://github.com/QwQBiG/QwQBiG.github.io/tree/0c220e6) 为基线。下文是迁移方案。站点尚未引入 [Apache Asyncband](https://github.com/apache/asyncband/tree/v0.8.1) 或 [FastLabs](https://github.com/fast) 的库。

| 优先级 | 位置 | 决策 |
| --- | --- | --- |
| 先做 | 静态资源 | 恢复音频自动版本号。把 JS 和 WASM 作为一组发布，先用同一种摘要算法 |
| 迁移时对照 | 画廊 | 对比两个循环消费同一队列的做法与 Asyncband 的 `semaphore`、`completion`。两版采用相同的预热规则 |
| 有实测需求再引入 | 文章与评论 | 先记录重复读取，再决定是否用 `singleflight` |
| 维持现状 | 首页、计时器 | 保留原生播放手势、立绘切换逻辑与浏览器时钟 |

## 画廊的两条预热链为何会变成七个任务

[入场逻辑](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/gallery-entrance.ts#L13-L59)正常时由两个循环按顺序预热高清图。缩略图失败时，每个失败回调都会直接启动高清图。等待 1,600 ms 后，计时器还会为所有未就绪的卡片启动高清图。这两条补救路径都绕开了正常队列。

用原站清单中的七张图调用原函数，模拟图片元素和时钟，让所有高清图的解码保持等待。统计点击前已经设置高清图地址并调用解码的元素数。

| 模拟条件 | 高清图任务数 |
| --- | ---: |
| 缩略图全部就绪 | 2 |
| 缩略图都未完成，触发超时 | 7 |
| 缩略图全部失败 | 7 |

这是脚本层的任务数。浏览器如何调度网络和解码、真机上多久能看清图片，仍须单独测量。原站[已经共享同一图片的解码结果](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/gallery-images.ts#L33-L81)，迁移时应保留。

### Rust 版的调度规则

1. 首屏缩略图和入场动效照常开始。正常预热、失败补图和超时补图共用两个后台名额。优先补没有任何可用画面的卡片。使用 [Semaphore](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/semaphore/mod.rs#L201-L213) 时，先取得许可，再设置 `srcset` 和 `src`，在解码结束或失败后释放。为卡死的任务安排超时与清理。
2. 读者点开的图片直接启动，或提升已启动请求的优先级。若任务仍在排队，取消它的排队项，再启动主动请求。避免等待同一个先进先出队列。保留可见缩略图，高清图解码成功后再切换。
3. 每个图片节点、每一代候选图共用一个 [Completion](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/completion/mod.rs#L18-L29)。入场、预热和放大都能读取同一次解码结果。失败、发布者退出或旋转屏幕后 `currentSrc` 改变时，允许下一次尝试。旧任务不得覆盖新图。
4. 页面退出时清理等待者和监听器。释放 Rust 许可不会自动中断浏览器请求。对可取消的 fetch 使用 `AbortController`，对已启动的图片解码核对节点和代际再写回。分别观察队列长度、仍在下载的请求和解码任务。

**验收方法**　固定图片、动效、缓存和网络条件，在桌面、Android 与 iOS Safari 对比原站、简单队列和 Asyncband 版。覆盖首张图卡住、七张图超时、连续点开末图、旋转和离开再返回。记录首张可见时间、点击到高清显示的中位数和 p95、重复请求、峰值内存和压缩后的 WASM 大小。如果两个普通循环就能满足相同要求，优先保留简单队列。

## 让缓存跟随文件变化

**音频**　[原站](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/components/widgets/MusicWidget.astro#L6-L17)对每种编码分别计算 SHA-256，取十六进制前 12 位。[Rust 首页](../site/src/home/widgets.rs)暂时手写这两个值。实算 MP3 为 `e2b3de65066e`，AAC 为 `c1872a1531e4`，目前均匹配。以后同名换歌若漏改版本，[播放器](../browser/src/music.rs)仍可能读到旧缓存。迁移时在原生构建阶段按原规则生成，验证未改的格式仍命中缓存、只更新一种格式时只变一个 URL。

**模块**　[HTML 预加载](../site/src/main.rs)与[启动脚本](../site/src/boot.js)使用固定 URL。生成的 JS 按 `new URL('home_bg.wasm', import.meta.url)` 定位 WASM，只给 JS 加查询参数不会把版本传给 WASM。

建议在 wasm-bindgen 和可选的 wasm-opt 完成后，按固定顺序读取两个最终文件，把文件名、长度和字节一起计算版本。用同一份清单生成两处预加载和一次动态导入。将两个文件放在 `/pkg/<version>/` 下，保留它们的相对文件名。

- 相同输入应复用 URL。只改 JS 或只改 WASM 都应切换整组 URL。首访两个文件各下载一次。
- 发布前用旧 HTML 访问新产物，验证上一个版本仍可用。限制保留的版本数，防止 `dist/` 随发布增长。测试模块不可用时的原生播放和普通链接。
- 先复用音频所需的摘要实现。如果生成全站索引或大量资源时，摘要计算确实占用明显时间，再对比 [Hashcrew 0.3.0](https://github.com/fast/hashcrew/tree/v0.3.0) 的 `xxhash` 功能。只在原生构建端使用，限于缓存标识。版本化主要解决更新一致性，首访速度需另测。

## 其他候选库的适用边界

- **重复读取**　[Group::work](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/singleflight/mod.rs#L18-L43) 可以合并同一时刻的同键读取，完成后不缓存。先检查预取与正式导航的重复率。评论页只合并完全相同的列表读取，键包含服务、原路径、分页、排序、登录与数据版本。可共享解析后的 `Rc<Result<…>>`，避免 `try_work` 在错误后触发隐式重试。保留[原来的超时与取消逻辑](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/waline-api.ts#L19-L67)，单个等待者离开不应中断其他读者。发布、点赞和审核始终独立执行。
- **计时器**　[watch](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/src/watch/mod.rs#L18-L39) 适合同一实例内多个组件订阅当前状态，会合并中间更新。每次点击和到点提示需单独处理。保留[单调时钟和恢复逻辑](https://github.com/QwQBiG/QwQBiG.github.io/blob/0c220e6/src/scripts/focus-timer.ts#L33-L45)、`iqwqi.focus-timer.v1` 和跨标签页存储事件。[Fastant 0.1.11](https://github.com/fast/fastant/blob/08e79814d392d4f5c2cd7662ce1485f57f684db5/src/lib.rs#L49-L82) 的硬件计数器路径只用于 Linux x86 系列，无法给浏览器带来该项加速。
- **构建诊断**　先分别记录 Cargo 编译、内容解析、渲染、索引和复制资源的用时。多页生成有并发且难定位耗时后，再考虑把 [Fastrace](https://github.com/fast/fastrace) 作为原生构建的可选诊断依赖。访客页面无需承担这部分开销。

## 隔离实验记录

- Rust 1.100.1，目标 `wasm32-unknown-unknown`，使用 [Asyncband 0.8.1](https://github.com/apache/asyncband/blob/v0.8.1/asyncband/Cargo.toml#L44-L76) 的四个功能。在 Node 22.23.2 的 WebAssembly 引擎中用三个键重复手动轮询。两个许可下七个申请先通过两个，释放一个后下一个通过。两个等待者与后来的观察者读到同一结果，发布者提前退出可被观察。连续发布两个状态后读到末值。同键重叠计算只执行一次，完成后再调用会重算，取消和失败后等待者可以接手。实验未覆盖浏览器事件循环、网络与真实设备。
- 用 Hashcrew 的 `xxh3_128` 对首页最终 JS 和 WASM 做小样本测试。固定前缀 `home-pkg-v1`，依次加入各文件的 64 位小端长度和字节。重复输入得到相同值，分别翻转任一文件首字节的最低位均改变结果。只修改内存副本。该实验验证版本联动，未比较哈希速度。
