# MyWeb-Rust · 静态页面与浏览器交互

## 目标与边界

在 GitHub Pages 可直接托管的 HTML 中重建 iqwqi.win 的首页、计时器、画廊、四季阅读日历、诗集、技术文章、系列、标签和归档。首页首屏不等待 WASM。读者在脚本失败时仍应看到完整的卡片、第一张立绘，并能打开链接。保留既有字体、渐变、玻璃、呼吸动效和 924px 断点。测试阶段只发布到本机，未迁移的链接指向原站。

## 架构决策

1. 原生 Rust 使用 Dioxus 组件和 dioxus-ssr 输出 `/`、`/timer/`、`/gallery/`、`/calendar/`、`/cs/`、`/poetry/`、`/series/`、`/tags/`、`/archives/`、`/search/`、`/about/`、`/friends/`、`/garden/`、各标签和体裁的列表及公开作品路径。路由由内容清单枚举，部署只需要静态文件。
2. 浏览器只接收静态文档、CSS、媒体及当前页面的交互模块。用 Rust、wasm-bindgen、web-sys 为现有节点绑定行为，避免为 11 个首页区域重建整页或把构建期依赖带入 WASM。用标准 HTML 链接和浏览器原生媒体能力兜底。
3. 资源在本项目独立保存，复用原图的多分辨率版本和本地字体。首页只预加载首张立绘和关键字体。后续表情按屏幕尺寸加载，切换前解码。音乐要在用户手势内启动，禁止自动出声。
4. 内容与 UI 分离。静态页面在构建时生成，站内检索在浏览器本地完成。文章、诗歌统计与索引共用 Rust 内容模型，保留历史链接、评论路径及 Markdown。
5. 取消动效偏好、键盘操作、手机首触、无脚本导航列入验收。桌面和窄屏按原站截图与节点位置对照。冷启动区分文档出现、立绘就绪和交互绑定就绪。

## 从内容到页面

```text
site/{home,reading,poems}.yaml + samples/ + poems/ 或 CONTENT_DIR/{cs,poetry} → site/src/content.rs
                                              │
site/src/home.rs + cards.rs + startup         ├─ dist/index.html
site/src/timer.rs + cards.rs                  ├─ dist/timer/index.html
site/src/calendar.rs + calendar_index.rs      ├─ dist/calendar/index.html
site/src/gallery.rs + gallery/manifest.json   ├─ dist/gallery/index.html
site/src/articles.rs + listing.rs + reader.rs ├─ dist/cs/**/index.html
site/src/browse.rs + browse/ + listing.rs    ├─ dist/{series,tags,archives}/**/index.html
site/src/search.rs                           ├─ dist/search/index.html + dist/posts.json
site/src/about.rs + friends.rs + profile.rs  ├─ dist/{about,friends}/index.html
site/src/garden.rs + garden/                 ├─ dist/garden/index.html
site/src/poetry.rs + poetry/ + reader.rs     └─ dist/poetry/**/index.html

browser/ + ui/       → dist/pkg/<home-version>/{home.js,home_bg.wasm}
timer-browser/ + ui/ → dist/pkg/<timer-version>/{timer.js,timer_bg.wasm}
calendar-browser/ + ui/ → dist/pkg/<calendar-version>/{calendar.js,calendar_bg.wasm,calendar.css}
gallery-browser/ + ui/ → dist/pkg/<gallery-version>/{gallery.js,gallery_bg.wasm,gallery.css}
reading-browser/ + ui/ → dist/pkg/<reading-version>/{reading.js,reading_bg.wasm,reading.css}
search-browser/ + ui/ → dist/pkg/<reading-version>/{search.js,search_bg.wasm}
comments-browser/ + ui/ → dist/pkg/<reading-version>/{comments.js,comments_bg.wasm,comments.css}
profile-browser/ + ui/ → dist/pkg/<profile-version>/{profile.js,profile_bg.wasm,about.css,friends.css}
garden-browser/ + ui/ → dist/pkg/<garden-version>/{garden.js,garden_bg.wasm,garden.css}
static/              → dist/{fonts,generated,music,diagrams}
```

| 模块 | 责任和边界 |
| --- | --- |
| `site/src/content.rs` | 默认读取首页快照、公开目录和样本文本。指定内容目录时，从 Markdown 的 YAML 头读取元数据，排除草稿和隐藏内容。系列单独统计，热门标签只计技术文章，每篇去重 |
| `site/src/home.rs`、`home/`、`cards.rs` | 生成 11 个区域、SVG、响应式图片和普通链接。标题和标签由渲染器转义 |
| `static/styles/` | 基于原站 0c220e6 的首页、计时器、日历、画廊、诗集、技术文章、个人页和友链 CSS，作用域标记改用稳定属性。字体、玻璃、工具类和关键帧保存在本地，上游样式变化需手动同步 |
| `startup/src/lib.rs` | 首页先响应音乐和表情点击。主模块接管后解除临时监听，失败时恢复原生播放器 |
| `site/src/assets.rs` | 把启动模块嵌进首页，用 Hashcrew 为每页配对的绑定文件与 WASM 生成版本目录 |
| `ui/src/` | 共享 DOM 事件绑定、玻璃卡片倾斜、焦点、滚动和页脚返回顶部行为 |
| `site/src/timer.rs` | 输出 SVG 表盘、输入框、浮动导航和静态恢复入口 |
| `timer-browser/src/` | 状态机、存档、跨标签同步、计时调度、表盘和 Web Audio 提示 |
| `site/src/calendar.rs`、`calendar_index.rs` | 渲染山水插图、日历和阅读栏，按发表时间合并文章与诗摘 |
| `calendar-browser/src/` | 按本地日期标注月历、处理键盘与触控、恢复阅读位置 |
| `site/src/gallery.rs` | 从本地图片清单生成照片链接、首图预加载和各尺寸候选。布局和浏览器选图共用一组断点 |
| `gallery-browser/src/` | 恢复照片位置、调度解码，处理拖动、放大和触摸翻页 |
| `site/src/garden.rs`、`garden-browser/src/` | 预渲染温室和控件。浏览器按日期绘制植物、天气与访客，处理浇水、寻宝和收藏 |
| `site/src/poetry.rs`、`poetry/` | 按发表时间排列体裁，置顶只影响诗集和体裁内的作品顺序。通过共享 Markdown 渲染器输出诗行、段落和长文 |
| `reading-browser/src/` | 诗歌和文章导航、诗题与诗摘筛选、代码搜索、目录、图表交互，按需加载全站搜索和讨论区 |
| `site/src/search.rs`、`search-browser/src/` | 生成公开索引，在本地匹配、排序、高亮，恢复当前历史条目的查询和焦点 |
| `site/src/about.rs`、`about/`、`friends.rs` | 从公开作品生成唱片、年份索引和作品清单，从友链名单生成站点卡片 |
| `site/src/profile.rs`、`profile-browser/src/` | 共用一份交互模块，分别加载个人页或友链样式。只在个人页预加载封面 |
| `comments-browser/src/` | Waline 会话、评论读写、附件、折叠回复和手机编辑器 |
| `browser/src/portrait.rs` | 选择合适的图片尺寸，解码后用两层图片做 220 ms 交叉淡化。快速点击以最后一次请求为准 |
| `browser/src/music.rs` | 管理原生 audio、播放进度、静音、预热和带版本的缓存。缓存不可用时使用媒体地址。托管环境需支持 Range |
| `browser/src/date.rs` | 按访客本地时间更新时钟和月历，手机日历到视口附近再填充 |
| `browser/src/motion.rs` | 处理玻璃卡片倾斜、圆环跟随、导航转场和返回时的动画清理，尊重减少动态效果偏好 |
| `build.sh` | 编译 WASM、准备资源、执行渲染。每次使用独立的临时目录，退出时清除中间文件，保留静态站点 |

## 首屏与交互

首页内联 CSS，同时预加载字体、首张立绘和交互模块。浏览器先排版，再在原节点上绑定 Rust 事件。内联减少一次网络等待，代价是再次访问时无法独立缓存这部分 CSS。扩展到多个页面后，优先拆出可共享、带内容指纹的样式。

播放器第一次播放需要利用当下的用户手势，等 WASM 下载完成后再播放可能丢失授权。启动模块在点击回调里直接调用原生播放，始终复用同一个 audio 元素。表情按钮则暂存点击次数，模块就绪后处理。关闭脚本或模块加载失败时保留首图和普通链接，允许直接进入计时器或日历，并显示原生音频控件。

## 计时器

三个表盘独立保存。倒计时保存截止时间，秒表与毫秒计时保存累计时长和本次开始时间。前台以 performance.now() 计算间隔，回到前台后重新对齐本地时间。普通表盘在数字变化时更新，只有可见且运行中的毫秒表盘逐帧刷新。后台保留倒计时的截止提醒，浏览器冻结页面时无法保证准点出声。

Rust 使用 Asyncband watch 同步表盘状态和按钮，计时中的数字直接读取当前值。模式链接只决定当前标签页打开哪个表盘。跨标签页用 storage 事件，刷新或从历史缓存恢复时读取 `iqwqi.focus-timer.v1`，兼容旧的单计时器存档。浏览器按来源隔离数据，本地预览不能直接读取线上存档。

静态表盘保留原尺寸。加载完成前表单不可提交，超过五秒仍未就绪会显示重试和原站入口。从首页点击时钟时尝试预取计时器文档，让请求和导航动画同时进行。

## 四季阅读日历

日历页内嵌公开作品索引。文章链接取自本次构建的阅读目录，诗歌只收录路径、标题、日期和公开摘句。发布日期按原站使用的东八区计算，排除系列目录、草稿和隐藏内容。同一时刻的作品按原路径排序，避免构建方式改变每日诗句。切换日期和翻页无需再次请求索引。

`/calendar/` 跟随访客当地日期，`#YYYY-MM-DD` 固定某一天。日期运算复用 Chrono 的 `NaiveDate`，定时器只负责唤醒到下一个本地午夜。页面隐藏时取消唤醒，恢复时重新读取时间。日历按月日查找当天或往年作品，空白日根据距 1970 年元旦的天数轮换诗摘。

阅读栏使用浏览器原生滚动吸附。通过 `history.state.calendarReading` 保存日期和链接，在同一条历史记录中恢复位置。关闭脚本时立即显示原站日历与阅读链接，模块未就绪时等待五秒再显示。首页保留普通链接，不下载日历专用模块。

## 画廊

- **定位**　每个相框保留原站的 `photo-wall-{id}` 存储键和相对坐标。数据只在当前来源可见，本机预览无法读取线上域名的存档。无效记录按单张回退到椭圆上的默认位置。尺寸改变时由 CSS 按旋转后的边界约束位置。
- **入场**　时间线由外层卡片控制，内层负责悬浮和抓起。前两张有可用画面或已用尽候选时一起放行，最多等约 1.6 秒，已等待模块的时间计入其中。其余卡片使用同一时间线。缺图时以清单内嵌的小图垫底。模块未到时 CSS 也能展开，晚到时不重播。
- **加载**　浏览器先选择墙面缩略图。后台高清图任务在写入 `srcset` 和 `src` 前领取许可，下载及解码共用名额，12 秒超时释放。主动预览优先，借用墙上的高清节点，关闭时归还。旋屏后核对 `currentSrc` 和任务身份再显示。浏览器自身的响应式换图和用户主动选图不计入两个后台名额。

## 个人页与友链

About 使用与阅读目录相同的文章和诗歌，按上海时间分年。每六个有作品的年份组成一张唱片，从最早一年开始分组，最新的唱片放在前面。构建时按日期和同日发表顺序生成 SVG 刻线。作品清单包含每篇作品的真实链接，浏览器无需再取索引。

唱片和年份按钮共用 `#year-YYYY` 锚点。加载期间用 `:target` 和 `:has()` 选中对应的唱片、轨道和清单。模块就绪后，选年通过 History API 写入地址并转动反光层，保留各年已展开的清单。刷新或返回时按地址恢复。切换唱片时，若焦点在旧唱片内，焦点随之移到新盘的年份按钮。

友链的站点信息和复制文本使用同一份数据。模块绑定点击事件后才启用复制按钮。剪贴板调用失败时展开原生 `details`，连续点击只显示最后一次操作的结果。

## 植物园

独立地址 `/garden/` 沿用 Daily Green 的日期参数 `?date=YYYY-MM-DD`。未指定日期或日期无效时，使用上海当天的日期。RustCrypto 的 `sha2` 保留原版 v1 种子与取值顺序，确保旧链接、叶片数和印章能对应到原来那一天。日期计算和插画生成均在本地完成，页面无需访问 GitHub。

同源下继续读写 `daily-green-greenhouse-v1` 和 `daily-green-visitors-v1`，分别保存最多 48 个收藏日期和四位访客的初遇日期。翻页只更新场景、标本和当前日期标识。存储不可用时，收藏在本次打开期间仍可使用。

温室使用独立的样式、SVG 场景和 WASM 入口，不引入博客导航或阅读模块。部署时由静态服务器同时提供 HTML 和版本目录中的资源，单独下载 HTML 无法运行。

## 阅读系统

- **系列**　系列目录和正文共用章节排序。置顶系列排在前面，同组按最新成员的发表时间排序，空系列使用目录日期。汇总篇数按文章路径去重。
- **标签**　汇合公开文章和诗歌，排除系列目录。每篇作品内同一标签只计一次，卡片保留作者第一次使用的拼写。标签按数量降序、同数按中文排序，详情按发表时间排序。链接保留 `/tags/c%2B%2B/`，规范地址使用 `/tags/c++/`。构建只清理上次标签清单中已失效的页面。
- **归档**　只按技术文章的发表日期分组。年、月使用原生锚点，每一天链接到日历，日期保持东八区口径。
- **全站搜索**　`/posts.json` 只收录公开技术文章与诗歌，用已发布的系列名补充检索。诗摘优先补齐缺失或与标题重复的简介。快照缺正文时用 `live` 标记指向原站的结果。完整标题、完整短语、跨字段匹配依次排列，同级沿用索引的发表顺序。
- **加载与返回**　直接打开 `/search/` 时并行请求索引和搜索模块。站内切换由阅读模块按需加载，同一文档复用索引。输入法合成结束后再筛选。返回时优先恢复缓存的节点，超出缓存范围时从历史条目恢复查询与滚动位置。只有键盘打开结果后返回才主动恢复结果焦点。用户已操作时取消延迟定位。
- **导航**　三个目录复用阅读模块。标签与诗歌过滤器共用交互逻辑，各自把查询词存进当前历史记录。无脚本时所有列表和卡片仍可打开。

- **输入与输出**　`content.rs` 只把白名单元数据写入快照，正文另从本地公开 Markdown 或经过检查的样本读取。刷新快照不会复制文章。每次构建都记录实际生成的路径，切回样本构建时清除上次多出的正文。缺正文或内容不受支持时保留线上链接。
- **构建期渲染**　`pulldown-cmark` 解析 Markdown，标题与目录共享锚点。代码使用 `syntect` 和 `two-face` 输出静态高亮与行号，`math-core` 输出带原始公式标注的 MathML。现有 12 处 Mermaid 图使用 11 份从原站导出的静态 SVG，由源文本指纹匹配。修改或增加图表后需核对 SVG 并更新 `figures.rs`，否则该篇继续打开原站。浏览器无需执行 Mermaid。
- **诗歌**　构建时复用文章的页面外壳与讨论区。诗摘保留换行，日历单独折叠空白。诗集按需建立标题和诗摘索引，只在前两张卡片可见并停留时预取。筛选词存入各自的历史记录。Waline 请求沿用原客户端解码一次后的路径，规范链接保留 URL 编码。
- **导航**　阅读区共用基础样式和阅读入口，讨论区按需加载。预取和点击通过 Asyncband singleflight 合并。只接管同源、无查询和锚点的普通阅读链接。匹配样式版本和规范地址后替换 main，保留背景、浮动导航。最近三次访问分别保存正文 DOM、焦点和滚动位置；旧访问、请求失败或版本不同走整页导航。连续点击时取消旧请求并丢弃过期结果。
- **操作**　手机与桌面共用同一份目录。搜索只在需要时创建匹配高亮。表格、代码和长公式可独立滚动。无脚本时仍能阅读正文、跳到章节、查看原图、沿系列翻页。
- **评论**　距评论区 900 像素内加载独立的 CSS、绑定与 WASM，三个文件和阅读模块共用版本。样式和模块就绪后接管静态链接。距列表 500 像素内读取原路径下的 Waline 评论，每页 8 条一级评论。服务一次返回该页的子回复，展开时每次创建 5 条回复的 DOM。折叠状态跟随缓存的正文节点，未展示的数据由以线程节点为键的 WeakMap 保管。
- **身份**　使用 Waline 的登录界面。移动端请求新标签页，桌面端请求弹窗。只接受来自指定 Waline 源和当前登录窗口的消息。沿用 `WALINE_USER`，选中记住登录时使用本地存储，其他情况优先保存在当前标签页。登录变化时刷新列表，旧会话的读取结果不可覆盖新会话。
- **写入**　正文路径沿用末尾斜线。回复同时传直接父评论 `pid`、一级评论 `rid` 和被回复者 `at`。写入不合并、不自动重发。浏览器仅向配置的 Waline API 发送登录凭证，禁止请求跟随重定向。审核功能在 Waline 后台。

## 迁移原则

页面、事件处理、状态和加载失败处理使用 Rust。保留 Markdown、CSS、字体和媒体。构建脚本用 wasm-bindgen 生成浏览器绑定。原生构建端将 web 目标的默认初始化函数改为模块自动调用，并把首页启动 WASM 编为 data URL。该步骤依赖固定的 CLI 输出格式，升级工具时要重验。页面仍需要浏览器执行生成的 JS。

评论编辑器的预览显示原文与本地图片，服务端按 Markdown 处理。一次可选一张不超过 128,000 字节的 PNG、JPEG 或 WebP。列表只输出文本和允许的内嵌图片。样式或模块失败时保留原站同一路径入口。

## 已确定的技术选型

迁移以下功能时直接采用表中的选型。开发新功能时，异步任务协调优先复用 [Apache Asyncband](https://github.com/apache/asyncband)，通用库、开发工具和工程实践优先从 [FastLabs](https://github.com/fast) 选取。上游已有合适实现时，站点只负责业务逻辑和浏览器适配。

构建与运行模块见 [Cargo 工作区](Cargo.toml)。浏览器端按页面启用所需功能，原生构建工具留在构建端。

| 模块 | 选型 | 职责 |
| --- | --- | --- |
| 画廊 | Asyncband `semaphore`、`completion` | 预热与超时补图共享两个后台名额。主动点开的图片优先，同一高清图的解码结果供多个视图复用 |
| 文章与评论 | Asyncband `singleflight` | 合并同时发生的相同读取。导航和评论各自管理请求的取消、超时与结果写回 |
| 计时器与播放器 | Asyncband `watch` | 在同一页面内同步最新状态。用户手势、到点提示和跨标签页同步仍由浏览器事件驱动 |
| 资源版本 | Hashcrew `xxh3_128` | 为最终的 JS 和 WASM 生成同一个目录版本。音频继续沿用原站的 SHA-256 版本规则 |
| 构建诊断 | Fastrace | 按需开启原生构建追踪，分别观察内容解析、渲染、索引和资源复制 |

[技术选型与实验](docs/library-review.md)记录了各模块的实现约束、原站对照数据和验收方法。[贡献指南](CONTRIBUTING.md)已采纳 FastLabs Rust Style 的异步测试建议。

## 迁移顺序

1. **首页**。保留现有 DOM 层级和 924px 断点。下一项是真机核验 iOS 音频许可、Android 低端设备和弱网首次操作。
2. **计时器**。三种模式已接入。桌面和触控模拟结果见[验证记录](docs/verification.md)，仍需用真机核对锁屏唤醒和音频权限。
3. **阅读系统**。技术文章和系列阅读已接入。下一步用真机和隔离服务验证 OAuth 跳转、软键盘、真实写入和长时间阅读的内存占用。
4. **画廊**。照片墙、入场、拖动和预览已接入。仍需核验手机浏览器回收图片后的重解码和低内存设备的手势表现。
5. **四季阅读日历**。日历已接入，作品链接指向本次生成的阅读页面。
6. **诗集**。已接入总览、体裁和诗歌正文。
7. **系列、标签和归档**。已接入阅读系统，使用同一份公开内容索引。
8. **全站搜索**。已接入文章和诗歌检索，文章内的代码搜索独立运行。
9. **个人页与友链**。已接入唱片选年、年度作品清单和友链资料复制。
10. **植物园**。已接入独立温室和旧日期链接，保留 Daily Green 的收藏与印章。
11. **其他页面**。按页面拆分 WASM 入口。多个入口有共同需求时再提取共享库。

目前没有替换任何线上路径。原 Astro 站点独立可部署，关闭本地预览即可退出实验。首页通过不代表文章路由、评论、全站缓存和历史链接均已验证。
