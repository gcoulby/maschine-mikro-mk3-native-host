# Changesets

Each change that users would notice gets a changeset: a small markdown file in
this folder that says how big the change is and what it does. Add one with
`pnpm changeset` (or write the file by hand, see below).

```md
---
"mikro-mk3": minor
---

Step mode: tap a step, then turn the encoder to change its note.
```

`patch` = fixes, `minor` = new features, `major` = breaking changes to
config/session files or behaviour people rely on.

On push to `master`, the release workflow runs `pnpm run version`, which uses
the changesets here to bump the version and write `CHANGELOG.md`, deletes them,
syncs the version into the app, then builds and publishes a GitHub release.
Installed copies see it through the updater.
