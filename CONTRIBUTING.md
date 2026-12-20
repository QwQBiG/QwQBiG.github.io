# Contributing to MyWeb-Rust

Keep each change small enough to test and revert on its own. Use English for issue titles, commits and pull requests. Preserve the language of the writing and the surrounding documentation.

## From issue to merge

The [standalone homepage build](https://github.com/QwQBiG/MyWeb-Rust/issues/1) is an example of one change that crosses the content and build layers.

| Item | Convention | Example |
| --- | --- | --- |
| Issue | Describe one observable outcome | Build the Rust homepage from a fresh clone |
| Branch | Use a short area and a lowercase, hyphenated name | `homepage/static-build` |
| Commit | Start with a verb and reference the issue | `Read a public snapshot when no content directory is supplied (#1)` |
| Pull request | Summarize the result and link the issue in the body | `Build the homepage without a second checkout` |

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
| Content or build | A clean build, representative URLs and expected output. Check explicit content input separately from the snapshot. |
| Layout or input | Desktop and narrow-screen observations. Include the viewport and input method. Check both sides of an affected breakpoint. |
| Loading or playback | Cold and warm visits. Delay or block the interaction module and check what the first tap does. |
| Reading or comments | A direct link, rapid navigation, Back and the original comment path. Check for late responses on the wrong page. |
| Documentation or templates | Check examples, links, file paths and any changed form fields. |

Report emulated devices as emulated. For a performance claim, include the baseline, environment, number of runs and measured result. Remove personal details from logs, URLs and screenshots.

### 4. Review and merge

Open a draft against `main` and fill in **Changes** and **Verification**. Use `Closes #123` when the pull request finishes the issue, or `Refs #123` for a partial step. Link follow-up work and call out any untested behavior that matters to the change.

Mark the pull request ready when the latest revision has been checked. Follow the repository's required reviews and checks. After merge, confirm the issue state and the checks on `main`, then remove only the merged working branch.
