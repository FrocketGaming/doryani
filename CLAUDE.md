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

After every fix or feature, the agents below look at the work before it is called done and before
its pull request is opened. The reviewer, the playtester and the designer start together (the
designer where the change alters what is on screen). The playtester and the designer each use the
app, and a checkout runs one copy of it at a time (`scripts/drive-app.mjs`), so they work in two
checkouts, the second checked out at the commit under review; each one's brief says which. Give
each the issue number, the branch, what was changed and how the change shows in the app.

A change only to these working rules (this file and the agent definitions in `.claude/agents/`)
goes to none of the agents. It still has its issue, branch and pull request, and is merged once CI
is green, ahead of other work.

1. The `reviewer` agent (`.claude/agents/reviewer.md`) reviews the code (with the code-review skill
   for a large change), runs the tests the change can affect and checks the work against its issue. It answers "Done and working", "Done and working, with
   corrections", "Not done" or "Not verified". On "Not done", fix what it lists and run it again.
2. The `playtester` agent (`.claude/agents/playtester.md`) runs alongside the reviewer and the designer. It uses the change in the desktop app (`scripts/drive-app.mjs`; see "Which app" below) as a player would and answers "It
   worked", "It partly worked", "It did not work" or "Could not test", with what it found and what
   it liked and disliked. For a change no player can see (a
   refactor, a test, a script) it walks through the part of the app the change touches, to show
   that nothing broke. Only a change that touches no part of the app (documentation) has nothing
   to walk through; say that plainly.
3. The `designer` agent (`.claude/agents/designer.md`) runs alongside the reviewer and the
   playtester, on any change that alters what is on screen. It looks at the changed screens in the desktop app and
   gives UX and UI feedback: how clear, easy and good-looking they are, and whether they keep the
   app's own character. It answers "Good as it is", "Good, with things to improve" or "Needs
   work", with defects, ranked suggestions and quality-of-life ideas. It does not wait for the
   playtester's report: whoever made the change reads the two together.

- Review goes a pull request at a time: one fix or feature, or a few small ones that share a
  screen. A batch of many changes is split before it is reviewed, not after.
- Whoever makes a change to `src/` looks at it in the app before sending it to review, and
  again after each fix. The development copy of the app shows a saved change at once, with no
  rebuild (`node scripts/drive-app.mjs build-dev` once, then `start dev`).
- Which app: a change only to the screens' code (`src/`) is reviewed, played and pictured in
  the development copy, whatever its size, so that no round waits on a release build. A change
  to the Rust code (`crates/`, `src-tauri/`) or the game data (`data/`) is reviewed in the
  built app, built from the commit under review (`start dev` refuses to run on such a change
  until `build-dev` is run again, so the development copy cannot show it stale). Either way
  the agents check the commit under review: the change is committed, with nothing uncommitted
  in `src/`, before they start (`shot` refuses a proof picture from the development copy
  otherwise), and each one's brief says which app to use.
- A problem the reviewer or the playtester finds in the change is fixed, and both run again on the
  fix (with the designer, where the fix changes what is on screen): on what the fix changed and what sits beside it, not on the whole change again. Tell them
  what changed since their last run.
- "Done and working, with corrections" lists slips that change no behavior: a line of
  documentation, the wording of a commit message, a stale reference. Whoever made the change
  corrects them and shows in the report the corrected lines and `git diff <the commit reviewed>
  HEAD --stat`, which names only the files the corrections were in (and is empty when only a
  commit message changed); the reviewer does not run again for them.
- A problem that was there before the change (the playtester's and the designer's "Seen in
  passing") gets an issue of its own. It does not hold the change back and is not fixed in it.
- A defect the designer lists (contrast below standard, clipped text, a control with no visible
  focus) makes its verdict "Needs work". What it names is fixed, and the reviewer, the playtester
  and the designer run again on the fix, side by side.
- The designer's suggestions and ideas, and the playtester's dislikes and questions, come to
  whoever made the change, in the agents' reports. Only the ones worth building are passed on to
  the owner: wording that is wrong or misleading, friction a player would really hit, an
  accessibility gap. Polish on what the change itself just built, matters of taste, and ideas with
  no player problem behind them are left out, and the report to the owner says in a line each what
  was left out and why. What is passed on goes in the gallery's Feedback list, recorded by whoever
  made the change (`node scripts/proof.mjs feedback`, with the agent's picture and a `--why`). It is
  the owner's to choose from: it is not built in the same change unless the owner asks.
- Work is reported as done only on "Done and working" (or "Done and working, with corrections"
  once the corrections are made) and "It worked" (the reviewer's verdict alone
  where there was nothing to walk through), and, for a change to what is on screen, when the
  designer has run and answered "Good as it is" or "Good, with things to improve". Anything else is reported as exactly what the agents
  said, with what could not be checked.
- What the playtester liked is passed on to the owner as written; its dislikes go through the same
  choice as the suggestions above.
- None of the agents fixes, commits, pushes or comments. Whoever made the change does those.
- Each agent records its verdict for the proof gallery as it reports
  (`node scripts/proof.mjs verdict <issues> <agent> <verdict>`), so that the owner sees it beside
  the pictures. Nobody records a verdict for an agent, with one exception: where a change with
  pictures has nothing for the playtester or the designer to do, whoever made the change records
  "Not needed" for that agent, with the reason.
- Their reports are where the pull request's "what was tested" and "what was not tested" come
  from.

## Proof of done

A fix, feature or enhancement is not reported as done on someone's word, and not on passing tests
alone. The report to the owner, and the pull request, carry all three of these:

1. The reviewer's verdict on the code and the documentation, with its findings.
2. The playtester's verdict on the change itself, from using it in the desktop app (see "Which app").
3. Pictures from the desktop app: for a fix, the screen showing it fixed (and the wrong behavior
   before it, where that can still be shown); for a feature or enhancement, a walk-through, one
   picture a step, in the order a player would do it. Give each picture's path, and show the
   pictures themselves wherever they can be shown. Each picture has a note saying what it shows
   and what to look for in it, and its theme, its window size, who took it and, for a fix, whether it
   is before or after the change (`node scripts/proof.mjs note`): the gallery prints these above
   the picture and marks a picture with no note, theme, window size or taker. Each issue with
   pictures also says, in plain words for someone who has not read the issue, what the problem
   was and what the fix is (`node scripts/proof.mjs about`, written by whoever made the change):
   the gallery prints both above the issue's pictures, and the change cannot be accepted without
   them. The pictures are saved in the issue's proof
   folder (`node scripts/proof.mjs dir <issue>`), where the owner reviews them in one page
   (`node scripts/proof.mjs open`) and deletes them when done; a change that closes several issues
   keeps each issue's pictures in that issue's folder.

A change to what is on screen carries a fourth: the designer's verdict and its lists.

If any of these is missing, the work is reported as unproven, with what is missing and why.
The one exception is a change that touches no part of the app (documentation): it has nothing to
walk through, so its proof is the reviewer's verdict alone, and the report says that there are no
pictures and why. A change only to the working rules needs no proof at all (see Review).

## Design system

- `DESIGN.md` records the app's design system as the app uses it: the palette and what each
  color means, the type, the spacing and the named rules. The `designer` agent checks screens
  against it.
- A change that adds to the design system or changes it (a new color or meaning, a new kind of
  control, a new type size) updates `DESIGN.md` in the same pull request.

## Feature map

- `FEATURE.md` lists every feature of the app: what it does, where its code is and what tests it.
- A change that adds, changes or removes a feature updates `FEATURE.md` in the same pull request,
  along with the README and the page under `docs/guide/` where they describe it.

## Pull requests

- Nothing is pushed straight to `main`. Work goes on a branch (lowercase, hyphenated:
  `fix-offhand-import`), the branch is pushed, and a pull request is opened for it.
- The pull request lists the issues it closes (`Closes #12`), says what was tested and how,
  and says plainly what was not tested.
- An issue the change does not finish is never written straight after "close", "fix" or
  "resolve" in any form, in the pull request's text or in a commit message: GitHub acts on both
  ("not fixed: #12" closes #12 when the pull request merges, and so does "this closed #12 by
  mistake" in a commit body). Write "left open: #12", or put other words between ("the mistake
  that shut #12"). Give the reviewer the draft of the pull request's text with the change, so
  that it reads the draft and the commit messages for this before the pull request is opened.
- A pull request is ready once everything required of it has signed off: CI is green, the
  reviewer has answered "Done and working" (or "Done and working, with corrections" and the
  corrections are made), and the playtester and the designer have passed it where the change
  needs them (see Review); for a change only to the working rules, CI alone. Anything short of
  that is not merged: it is reported to the owner as
  it stands. The owner can hold any pull request back by saying so. Where all that is short is
  the playtester's "It partly worked", the owner may accept the change with that limitation
  ("Accept with this limitation" in the proof gallery, or by saying so).
- A ready pull request with proof pictures is merged by the owner. It is reported to the owner
  as ready; the owner looks through the pictures in the proof gallery
  (`node scripts/proof.mjs open`) and accepts the change there, which merges the pull request,
  or sends it back with a note (`node scripts/proof.mjs status` shows the note). Nobody else
  merges it, unless the owner says to.
- A ready pull request with no pictures is merged without waiting to be asked. Only a change
  that touches no part of the app has none (see Review): a change that touches the app is not
  ready until its pictures are taken, so it always goes to the owner.

## Releases

- A release is a version bump in its own commit, with its own issue and pull request, like any
  other change. Installers are built by GitHub Actions from a `v*` tag; the tag is pushed after
  the pull request is merged, and only when the owner asks for it.
