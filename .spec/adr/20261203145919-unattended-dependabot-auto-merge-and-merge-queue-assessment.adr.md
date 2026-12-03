---
id: adr:kinekino/20261203145919
title: Unattended Dependabot auto-merge and merge queue assessment
status: active
created: 2026-12-03T14:59:19Z
updated: 2026-12-03T15:00:39Z
rel:
  governs: [.github/workflows]
  depends_on: [sot:kinekino/shared-automation-rules, adr:kinekino/20261116062843]
---

# Unattended Dependabot auto-merge and merge queue assessment

## Context

Under the shared automation rules (`sot:kinekino/shared-automation-rules`), `main` is protected by ruleset `main-protected` (`.github/rulesets/main-protected.json`) with `strict_required_status_checks_policy: true`, `allowed_merge_methods: ["merge"]`, and five required checks (`lint`, `Public surface`, `Secret scan`, `test (ubuntu-26.04)`, `History`). Agents enable GitHub auto-merge (`gh pr merge --auto --merge`) immediately after opening a pull request (playpilot H7), and never merge pull requests directly without `--auto`.

In practice, Dependabot pull requests (for example #75, #76, #80) routinely stalled waiting for the owner even when all five required checks passed:

1. Dependabot does not enable auto-merge when opening a pull request.
2. Once all required checks pass, GitHub marks the pull request `CLEAN` and rejects `gh pr merge --auto` (auto-merge can only be enabled while a merge requirement is still pending).
3. On `pull_request` events triggered by `dependabot[bot]`, GitHub downgrades `GITHUB_TOKEN` to read-only, so a `pull_request` workflow cannot enable auto-merge; meanwhile `pull_request_target` is forbidden by C4.4.
4. With `strict_required_status_checks_policy: true`, a Dependabot pull request that falls behind `main` must be rebased before merging, and agent tooling cannot reliably post `@dependabot rebase` comments (#30).

Separately, C2.4 requires a `v-tags` tag ruleset as soon as a release workflow exists; `.github/workflows/release.yml` exists, but `.github/rulesets/v-tags.json` was missing.

## Decision

1. **Enable Dependabot auto-merge via `workflow_run` on `Public surface`.**
   - `.github/workflows/dependabot-auto-merge.yml` triggers on `workflow_run` (`workflows: ["Public surface"]`, `types: [completed]`) with top-level `permissions: contents: read` and job-level `contents: write` and `pull-requests: write`.
   - `Public surface` finishes in ~20 seconds while `test (ubuntu-26.04)` takes ~7–13 minutes, so `gh pr merge --auto --merge` runs while the PR is still pending checks and is accepted by GitHub.
   - The workflow never checks out PR code and never uses `pull_request_target` (preserving C4.4). It inspects PR metadata, changed filenames, and patches only through the GitHub API.
   - It refuses auto-merge (and adds `needs-human` where appropriate) if the PR is a draft, already labelled `needs-human`, touches protected governance paths (`.github/rulesets/`, `.github/settings/`, `.github/labels.json`, `.spec/sot/shared-automation-rules.sot.md`, or the auto-merge workflow itself), crosses an exact `=` version pin in `Cargo.toml`, or declares a `semver-major` update.
2. **Add `.github/rulesets/v-tags.json` (C2.4).**
   - Protects `refs/tags/v*` with `deletion`, `non_fast_forward`, and `update` rules. Applying it to GitHub remains an owner task from the owner's computer (C2.7).
3. **Merge Queue assessment (deferred to owner decision).**
   - GitHub Merge Queue supports the `merge` method and would eliminate `strict_required_status_checks_policy` rebase races between concurrent agent and Dependabot PRs.
   - Adopting Merge Queue requires adding `merge_group` triggers to `ci.yml` and `public-surface.yml` and enabling the `merge_queue` rule in `.github/rulesets/main-protected.json`. Because `main` currently has low PR concurrency (one agent lock unit per repository, C1.5) and `Public surface` checks `pull_request` title/body metadata that `merge_group` events do not carry, Merge Queue is **not enabled now**; revisit only if multi-PR rebase contention becomes frequent.

## Alternatives rejected

| Alternative | Why not |
|---|---|
| `pull_request_target` workflow for Dependabot auto-merge | Explicitly forbidden by C4.4; introduces privileged execution risk on PR events. |
| Allowing agents to run `gh pr merge` without `--auto` | Violates C7.1 and playpilot H6 guard hook; weakens the separation between agent execution and merge authority. |
| Enabling GitHub Merge Queue immediately | `merge_group` events do not include PR title/body for `Public surface` scanning (C4.1) and would require changing required-check semantics across `ci.yml` and `public-surface.yml`. |

## Consequences

- Safe Dependabot patch/minor PRs automatically get GitHub auto-merge enabled ~20 seconds after opening and merge via merge commit once all five required checks pass.
- Major updates and exact-pin (`=`) bumps are automatically labelled `needs-human` and wait for measurement or owner review.
- `Settings drift` will report `ruleset v-tags: not applied` until the owner applies `.github/rulesets/v-tags.json` from their computer (C2.7–C2.8).
- Already-open `CLEAN` Dependabot PRs (#75, #80) predating this workflow still require one-time owner merge or a fresh push.

## Reversal conditions

- Revisit Merge Queue if repository concurrency grows beyond one active agent PR plus weekly Dependabot PRs and rebase contention causes regular stalls.
- Disable `.github/workflows/dependabot-auto-merge.yml` if GitHub changes `workflow_run` token permissions or if Dependabot PRs ever bypass `needs-human` classification.

