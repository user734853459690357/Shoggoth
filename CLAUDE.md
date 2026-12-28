# Shoggoth

## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues on `user734853459690357/Shoggoth` via the `gh` CLI. See `docs/agents/issue-tracker.md`.

Each ticket gets its own branch, `ticket-<n>-<slug>`, made before its first commit: from `main`, or from a blocker's branch while that blocker is unmerged.

### Triage labels

The five default triage labels are used as-is (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` plus `docs/adr/` at the repo root, both created when first needed. See `docs/agents/domain.md`.
