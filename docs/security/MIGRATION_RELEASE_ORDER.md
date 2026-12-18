# Database migration release order

SQLx applies migrations in ascending version order. The moderation feature in PR #6 owns migrations `0030` and `0031`. PR #6 was merged into `main` on 17 December 2026. The identity, dead-letter, command-admission and moderation-admission changes are introduced in the later migration range `0038` through `0043` in the current integration stack.

Required release sequence:

1. PR #6 is already merged. Confirm migrations `0030` and `0031` are applied to the target database before proceeding.
2. Review and merge PR #7, which establishes reproducible dependency resolution and legal inventory evidence.
3. Review and merge PR #8, which adds encrypted PostgreSQL backup and restore.
4. Review and merge PR #16, which integrates production hardening and backup credential safeguards. Apply migrations `0038` through `0043` only after the earlier required migrations are present.

PR #16 replaces the separate PR #14 and PR #15 review path for the combined production-hardening and backup-credential changes. Do not treat those source PRs as additional release steps.

Do not apply migrations `0038` through `0043` before PR #6 migrations `0030` and `0031`. The version gap is intentional and reserves room for independent feature branches. Never renumber an already-applied migration; if a migration has reached a shared database, add a new forward-only migration instead.

This sequence is a release dependency, not permission to merge or deploy automatically. Each merge and production migration requires explicit approval.
