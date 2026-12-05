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

## Review

After every fix or feature, two agents look at the work before it is called done and before its
pull request is opened. Give each the issue number, the branch, what was changed and how the
change shows in the app.

1. The `reviewer` agent (`.claude/agents/reviewer.md`) reviews the code with the code-review skill,
   runs the tests and checks the work against its issue. It answers "Done and working", "Not done"
   or "Not verified". On "Not done", fix what it lists and run it again.
2. The `playtester` agent (`.claude/agents/playtester.md`) runs after the reviewer has passed the
   work. It uses the change in the built desktop app (`scripts/drive-app.mjs`) as a player would and answers "It
   worked", "It partly worked", "It did not work" or "Could not test", with what it found and what
   it liked and disliked. Give it the reviewer's report as well. For a change no player can see (a
   refactor, a test, a script) it walks through the part of the app the change touches, to show
   that nothing broke. Only a change that touches no part of the app (documentation, an agent
   definition) has nothing to walk through; say that plainly.

- A problem either agent finds is fixed, and both run again on the fix.
- Work is reported as done only on "Done and working" and "It worked" ("Done and working" alone
  where there was nothing to walk through). Anything else is reported as exactly what the agents
  said, with what could not be checked.
- What the playtester liked and disliked is passed on to the owner as written. A dislike is the
  owner's to act on: it is not fixed in the same change unless the owner asks.
- Neither agent fixes, commits, pushes or comments. Whoever made the change does those.
- Their reports are where the pull request's "what was tested" and "what was not tested" come
  from.

## Proof of done

A fix, feature or enhancement is not reported as done on someone's word, and not on passing tests
alone. The report to the owner, and the pull request, carry all three of these:

1. The reviewer's verdict on the code and the documentation, with its findings.
2. The playtester's verdict on the change itself, from using it in the built desktop app.
3. Pictures from the desktop app: for a fix, the screen showing it fixed (and the wrong behaviour
   before it, where that can still be shown); for a feature or enhancement, a walk-through, one
   picture a step, in the order a player would do it. Give each picture's path, and show the
   pictures themselves wherever they can be shown.

If one of the three is missing, the work is reported as unproven, with what is missing and why.
The one exception is a change that touches no part of the app (documentation, an agent
definition): it has nothing to walk through, so its proof is the reviewer's verdict alone, and the
report says that there are no pictures and why.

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
