# Contributing to QwQBiG’s World

## Project layout

| Path | Responsibility |
| --- | --- |
| [src/content](src/content/) | Markdown, dates and tags. Keep published paths and Waline thread keys stable. |
| [site/src](site/src/) | Content parsing, Dioxus templates, feeds and static HTML |
| [web](web/) | WebAssembly interactions and [shared UI helpers](web/ui/). Keep ordinary links usable before modules load. |
| [static](static/) | Styles, media, fonts and their license notices |
| [tools/xtask](tools/xtask/) | Build orchestration and publication |

Prefer [Apache Asyncband](https://github.com/apache/asyncband) for coordinating async work and [FastLabs](https://github.com/fast) libraries where they fit. Keep build dependencies out of browser packages and enable only the features in use.

## Adding a project

Copy [a project entry](src/content/projects/garden/index.md) to `src/content/projects/<slug>/index.md`. Use lowercase letters, digits and single hyphens. The folder sets the public URL, so keep it stable when a repository moves. Use `draft: true` to keep work in progress out of the build.

Set `repo` to the GitHub owner and repository. Omit `launch` for a source-only project. Cards use `static/images/projects/<slug>.svg` when available and sort by ascending `weight`, then slug. The [project renderer](site/src/pages/projects.rs) handles optional custom previews.

The apex goes directly to GitHub Pages. The sales app and its API live on `cars.iqwqi.win`. Keep the [old dashboard bookmarks](site/src/publication/document.rs) out of the reader and sitemap. They must work without a redirect rule at the DNS provider.

## Local workflow

Follow the [setup instructions](README.md#本地预览). The preview uses the live Waline service.

| Command | Result |
| --- | --- |
| `./preview.sh` | Build and serve locally. Set `PORT` to change the default port of 4391. |
| `./build.sh` | Replace `dist/` after a successful build. Retain one previous browser revision when available. |
| `./build.sh check` | Run formatting checks, Clippy, workspace tests and a site build. |
| `./build.sh bench` | Measure three renders and asset sizes. Leave the preview untouched. |

For an alternate collection, set `CONTENT_DIR` to a directory containing both `cs/` and `poetry/`. The default is `src/content/`. Move unrecognized files out of `dist/` before building.

Check free space and the output location before compiling. Use the scripts so each run owns a private `target/run.*` directory. The launcher removes it on success, failure and handled signals. Verify that the reported directory is gone afterwards. After a power loss or forced stop, confirm ownership and check for active processes before removing a specific leftover directory. Preserve other jobs, previews, toolchains and shared caches.

Checks and Pages use the same [pinned Binaryen release](.github/actions/setup-site/action.yml). For matching local measurements, install that version of `wasm-opt` on PATH or set `WASM_OPT` to its executable. Each browser module and its bindings receive matching short import names before optimization. An unknown binding format keeps the original pair. After a wasm-bindgen upgrade, check the per-module savings in the build log and exercise both inline and external modules.

The optional `bench` report separates the median of three renders from compilation and static file copies. Span totals include overlapping work. After timing, it estimates the transfer cost of including a successor by compressing the same complete article HTML with and without that script. These gzip estimates are separate from browser measurements.

## Comparing phone connections

Open `/diagnostics/` in a fresh private session for each network. Select Wi-Fi or 5G and mark any proxy manually. Keep the tab visible and copy the report before closing all private tabs. The check makes ordinary page and comment reads. It does not upload results.

**Reading** samples paints until 1.2 seconds after the home module is ready. The check page may warm the connection, so its setup times are reported separately. Version 4 shows first byte, first contentful paint, module readiness and document transfer for both the homepage and the first technical article.

Each simulated Next click runs until one frame after the article changes. *Prefetch lead* measures how early the request started. *Wait* counts only time spent waiting for the response after the click. It can be zero when the next article is already available. *After wait* covers the rest of the switch through the sampled frame. An *included with article* result means the first click used content shipped with the initial page. Its network cost is part of the first document. A full reload interrupts the series.

Direct technical article links carry the reader stylesheet and module. In-page visits use a sibling `reader.json` containing the same article and metadata without the runtime. The generator includes at most one public successor in direct visits, capped at 224 KiB of escaped JSON and 18 KiB in a build-time gzip estimate. If that article has a small public successor, the reader can warm it before the first click.

Only selecting the expected article carries its successor across a swap. When the new article is validated, a pending or completed successor can leave room for one more small article. Both links must meet the publication and size limits. A completed request never starts another read on its own.

Static `reader.json` requests use the browser's default same-origin credentials so they can reuse the document connection. They stay on the current origin and never follow redirects. HTML reads and comment requests still omit credentials. When investigating a slow first remote read, compare connection IDs and setup time as well as server cache status.

Back restores the original bundled text with its history entry. Reopening the first Posts card or a bundled Next uses a fresh document and checks its URL and revision again. To verify, block the matching `reader.json`, open the link, go Back and open it again. Forward should restore the previous visit's own scroll and fold state.

After a frame, the reader may parse the current Next article during idle time if it is bundled or marked with a bounded following hint. This replaces cached text without adding a request. Media-bearing pages and busy browsers keep click-time parsing. Check immediate and paused clicks through several articles. Both must validate the destination and revision, show the same transition and restore the original article on Back.

Hidden documents, Save-Data and 2G skip optional requests. On reported 3G connections, only warm a destination on user intent. A click reuses an active prefetch and gives it a fresh 10-second budget once. To verify recovery, interrupt a reader request or return a 503. Check that the current URL and scroll position survive, retry works and the GitHub link opens the original Markdown where available. Missing payloads and revision mismatches still fall back to full HTML.

After a visible, top-level homepage loads on an unconstrained connection, the native player can buffer without playing. The first unseen portrait expression normally warms immediately. On a slow initial transfer it waits 350 ms so the first audio samples and reader CSS can arrive sooner. A first primary touch or pen press on the portrait can start that same image early. Only a click changes the expression. Cancel the gesture to check that the face stays put and the remaining expressions still wait one second after decode.

At most two background link hints run at once. If a clicked expression is still loading when hints would start, the queue checks every 125 ms for up to 500 ms. Playback and explicit navigation never wait for an image. Posts and its reader come first, followed by the latest work. Hover and focus prioritize a destination without changing its reader resource order. Selecting a card or changing the expression bypasses the queue.

The homepage body transfer time provides a local estimate for the similarly sized reader binary. Compare early taps and longer visits with a fresh cache, checking both list paint and reader readiness.

| Home transfer | Automatic hints | Selecting a reading list |
| --- | --- | --- |
| Up to 450 ms or unknown | After 250 ms, Posts and CSS | Warm the document and missing reader files |
| Over 450 through 900 ms | After 250 ms, Posts and WASM | Add the document and at most one missing file, CSS before bindings |
| Over 900 ms | Start shared CSS alongside audio, then open the link queue after 700 ms with small files before WASM | Warm only the document and CSS |

Posts includes its first public article when the escaped fragment fits both 64 KiB and an estimated 10 KiB gzip budget. Larger articles within the Next limits get a home selection hint instead. If neither is available, the first visible card can start a read immediately. Other suggestions keep their 300 ms delay. Check direct and in-page visits to `/cs/` and verify that Back restores the list.

**[Home cards](https://iqwqi.win/diagnostics/#cards)** opens a fresh homepage for each selected control. Posts and Series use the statistics card. Choose Welcome · Posts or Welcome · Series to measure the buttons on the welcome card separately. Repeat the same selection across networks. Timing includes the exit animation and ends one frame after the destination is ready. Destination TTFB and FCP start at navigation. Shared files may be cached. The preview skips automatic home preloading so earlier trials do not warm unrelated destinations.

## Version updates

Version badges follow the configuration on `main`. Set the Rust channel in [rust-toolchain.toml](rust-toolchain.toml), shared dependencies in [Cargo.toml](Cargo.toml) and Dioxus in [site/Cargo.toml](site/Cargo.toml).

- Edit exact version requirements before updating. For wasm-bindgen, also update the CLI archive checksum in [CI setup](.github/actions/setup-site/action.yml) and reinstall the matching CLI locally.
- Run `cargo update --dry-run` at the workspace root to preview compatible updates. Use `cargo update` for all dependencies or group related packages with `cargo update -p dioxus -p dioxus-ssr`.
- Review [Cargo.lock](Cargo.lock), run `./build.sh check` and commit the lockfile with any manifest changes.

## Pull requests

1. Find or open an issue with the affected route or command, observed behavior and expected result. Use English for issues, commit subjects and pull requests.
2. Branch from `main` with a short name such as `reading/restore-scroll`. Keep unrelated changes and private material out of the diff.
3. Use [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) for commit subjects and PR titles, e.g. `fix(reader): restore scroll position on back navigation`. Put the issue number in the PR description.
4. Open a draft against `main`. Include `Closes #123`, the change and verification results. For UI changes, cover desktop and narrow screens and identify emulation. For performance claims, include comparable measurements. Control timing and request order in async tests.
5. Mark the PR ready after checking the latest revision. Once required reviews and checks pass, use **Squash and merge**. Keep the PR title and number in the commit subject. Confirm the issue closed, verify [Pages](.github/workflows/deploy.yml) and remove the merged branch.

Only `main` publishes. Keep [static/CNAME](static/CNAME) in sync with the Pages domain. To roll back a squashed PR, revert its commit in a new PR. For older merge commits, use the first parent as the mainline.
