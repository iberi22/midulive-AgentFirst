# Contributing to this fork

This fork (`iberi22/midulive-AgentFirst`) tracks `midudev/midulive` upstream.
The plan and phase checklist live in [TODO.md](TODO.md); agent rules are in
[AGENTS.md](AGENTS.md).

## Build rule: cloud only

**Do not run Cargo builds on your machine.** All compilation, tests, clippy and
formatting happen on GitHub Actions (`windows-2025` / `macos-15`):

```powershell
git switch -c agent/<topic>
# ...edit without cargo...
git add -A; git commit -m "feat(scope): summary"
git push -u origin agent/<topic>
# the push already runs CI; follow it and download artifacts:
gh run list -R iberi22/midulive-AgentFirst --branch agent/<topic> --limit 1
gh run watch <run-id> -R iberi22/midulive-AgentFirst --exit-status
gh run download <run-id> -R iberi22/midulive-AgentFirst --pattern 'midulive-windows-*' -D dist\download
```

Formatting is remote too: dispatch the `fmt-fix` workflow (or let CI tell you
the diff and re-dispatch it). The toolchain is pinned in
[`rust-toolchain.toml`](rust-toolchain.toml).

## Branches, PRs and upstream sync

- Work on `agent/<topic>` branches in this fork; open PRs against
  `agent/windows-port` (integration) or `main` as the TODO indicates.
- The `upstream-sync` workflow runs daily: it opens a PR when upstream brings
  changes (CI compiles it in the cloud) or an issue listing merge conflicts.
  Please resolve conflicts in the PR instead of pushing merges to the branch.
- If CI fails, the `ci-failure-issue` workflow automatically opens an issue
  with the failed-run logs. Fix the cause; do not edit the issue away.

## Conventions

- Commits: Conventional Commits (`feat(obs): …`, `fix(windows): …`, `ci: …`).
- Code: keep all `unsafe` inside `crates/platform` (macOS) and
  `crates/platform-windows` (Windows); `src/` forbids unsafe code.
- Docs: international documentation standards — English prose, ATX headings,
  relative links, tables for inventories, and no secrets in examples. Update
  [`docs/`](docs/), [`CHANGELOG.md`](CHANGELOG.md) and [TODO.md](TODO.md) with
  your change. UI strings already ship in English/Spanish via `tr()`.
- Never commit or log stream keys, OAuth tokens, `service.json`, OBS profiles
  with credentials, or generated `config.json` backups.

## License

GPL-3.0-only with the upstream additional terms in [NOTICE.md](NOTICE.md)
(credit *"Based on Midulive by midudev"*; forks that publish builds need their
own name and icon — see [TRADEMARKS.md](TRADEMARKS.md)). Do not change the
license files.
