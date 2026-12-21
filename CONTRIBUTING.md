# Contributing to MyWeb-Rust

Keep each change small enough to test and revert on its own. Use English for issue titles, commits and pull requests. Preserve the language of the writing and the surrounding documentation.

## Reuse upstream Rust libraries

Use the [selected libraries](docs/library-review.md) when implementing the corresponding features. For new work, look first at [Apache Asyncband](https://github.com/apache/asyncband) for coordination between tasks and [FastLabs](https://github.com/fast) for reusable Rust libraries, tooling and engineering practices. Prefer a maintained upstream implementation over duplicating it locally.

Enable only the features the module uses. Keep build tools out of browser bundles. If a platform constraint, a compatibility requirement or measured overhead calls for a different approach, explain the trade-off in the pull request. Update the [architecture guide](docs/architecture.md) when the choice changes.

## From issue to merge

The [local Markdown library](https://github.com/QwQBiG/MyWeb-Rust/issues/41) is an example of one change that crosses the content and build layers.

| Item | Convention | Example |
| --- | --- | --- |
| Issue | Describe one observable outcome | Read every published article from a fresh clone |
| Branch | Use a short area and a lowercase, hyphenated name | `build/standalone-site` |
| Commit | Start with a verb and reference the issue | `Build all article and poem pages from local Markdown (#41)` |
| Pull request | Summarize the result and link the issue in the body | `Build the full library without a second checkout` |

### 1. Define the change

Search existing issues first. Use the bug form for a reproducible problem or the change form for a proposed improvement. Include the affected route or command and a result that another person can verify.

Use one primary label such as `bug`, `enhancement` or `documentation`. Add the relevant area when known. The same labels on the issue and pull request make related work easier to find.

### 2. Make a focused commit

Branch from the current `main`. Keep related implementation, tests and documentation together. Split independent fixes into separate commits. Review the staged diff, including generated content and media. Leave credentials, private drafts, personal paths and local build tools out of the repository.

Use the contributor's own Git identity. Keep the subject short and specific. Explain a constraint in the body when the diff alone would leave a reviewer guessing.

### 3. Verify what changed

Use the relevant checks from the README and record the results. A passing build alone cannot verify touch behavior.

| Change | Evidence to include |
| --- | --- |
| Content or build | Build from the checked-in Markdown. Check representative URLs, comment paths, feeds and the search index. Test an explicit `CONTENT_DIR` separately when changing the content reader. |
| Layout or input | Desktop and narrow-screen observations. Include the viewport and input method. Check both sides of an affected breakpoint. |
| Loading or playback | Cold and warm visits. Delay or block the interaction module and check what the first tap does. |
| Reading or comments | A direct link, rapid navigation, Back and the original comment path. Check for late responses on the wrong page. |
| Documentation or templates | Check examples, links, file paths and any changed form fields. |

Report emulated devices as emulated. For a performance claim, include the baseline, environment, number of runs and measured result. Remove personal details from logs, URLs and screenshots.

For timing and cancellation tests, control the clock and the order in which requests finish. Assert what the reader can observe, including late results after navigation. This follows the [FastLabs testing guidelines](https://github.com/fast/rust-style/blob/62f25302383a7dfe7bff451702f98fe82fbfeef1/README.md#L206-L210). Keep simulated scheduling results separate from device and network measurements.

### 4. Review and merge

Open a draft against `main` and fill in **Changes** and **Verification**. Use `Closes #123` when the pull request finishes the issue, or `Refs #123` for a partial step. Link follow-up work and call out any untested behavior that matters to the change.

Mark the pull request ready when the latest revision has been checked. Follow the repository's required reviews and checks. After merge, confirm the issue state and the checks on `main`, then remove only the merged working branch.

## Keep build artifacts short-lived

Run `./build.sh` for a preview update, `./build.sh check` for verification and `./preview.sh` to build and serve. The default input is `src/content/`. To preview a different library for one build, run `CONTENT_DIR=path/to/content ./build.sh` with both `cs/` and `poetry/` under that directory. Use these entry points for local work and CI. Direct Cargo commands skip the cleanup.

- Check the available space and output directory before compiling. The script prints both. Group related checks in one run so they can share compiled dependencies.
- Each run owns one `target/run.*` directory. The exit handler removes it after success, failure, HUP, INT or TERM. Local development builds omit debug symbols and incremental output. Each new run recompiles dependencies.
- Treat `dist/` as generated output. A successful build replaces the preview and keeps the preceding version of each browser module for open tabs. A failed build leaves the last good preview in place. Preserve the Rust toolchain, shared Cargo registry and other jobs' files. A project-local `.tools/cargo` installation reuses the registry index and compressed downloads and unpacks sources inside the temporary directory.
- After a run, check `du -sh target dist` if the preview exists. The run directory printed at startup should be gone. If a power loss or SIGKILL prevented cleanup, identify the exact directory from the log and confirm no process is using it before running `cargo clean --target-dir "$PWD/target/run.EXAMPLE"` with the actual directory name. Never clear the entire target directory or Cargo home to recover a single run.
- Keep new build steps inside the same cleanup boundary. Check a normal run, an invalid input and a handled interrupt. Verify that unrelated files survive and that the preview works without temporary files.
