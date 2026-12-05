# Working rules for this repository

These apply to everyone who commits here, people and coding agents alike.

## Issues

- Every commit is tied to a GitHub issue. If no open issue covers the change, open one first:
  say what is wrong or wanted and how it shows, not how it will be fixed.
- Name the issue in the body of the commit message: `Refs #12` while the work goes on,
  `Fixes #12` in the commit that finishes it.
- One issue per problem. A change that fixes two problems has two issues and two commits.

## Commits

- One logical change per commit. No commits that mix unrelated changes.
- Subject in the imperative, present tense ("Add feature", not "Added feature"), with a body
  that says what was wrong and what the change does about it.

## Feature map

- `FEATURE.md` lists every feature of the app: what it does, where its code is and what tests it.
- A change that adds, changes or removes a feature updates `FEATURE.md` in the same pull request,
  along with the README and the page under `docs/guide/` where they describe it.

## Pull requests

- Nothing is pushed straight to `main`. Work goes on a branch (lowercase, hyphenated:
  `fix-offhand-import`), the branch is pushed, and a pull request is opened for it.
- The pull request lists the issues it closes (`Closes #12`), says what was tested and how,
  and says plainly what was not tested.
- A pull request is merged only when the owner asks for it.

## Releases

- A release is a version bump in its own commit, with its own issue and pull request, like any
  other change. Installers are built by GitHub Actions from a `v*` tag; the tag is pushed after
  the pull request is merged, and only when the owner asks for it.
