# Database migration release order

SQLx applies migrations in ascending version order. The moderation feature in PR #6 owns migrations `0030` and `0031`. The Identity and dead-letter changes in PR #9 use migrations `0038` through `0041` so they remain later than the moderation migrations even though PR #9 is stacked on PR #8.

Required release sequence:

1. Merge PR #6 and apply migrations `0030` and `0031`.
2. Merge PR #7.
3. Merge PR #8.
4. Merge PR #9 and apply migrations `0038` through `0041`.

Do not apply PR #9 migrations before PR #6. The version gap is intentional and reserves room for independent feature branches. Never renumber an already-applied migration; if a migration has reached a shared database, add a new forward-only migration instead.

This sequence is a release dependency, not permission to merge or deploy automatically. Each merge and production migration requires explicit approval.
