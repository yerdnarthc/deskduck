---
name: implement
description: "Implement a piece of work based on a spec or set of tickets."
disable-model-invocation: true
---

Implement the work described by the user in the spec or tickets.

If the user passes a ticket reference, fetch it (and its spec, if any) from the issue tracker and state its title before starting. If the reference is ambiguous, ask.

Call the Skill tool with "tdd" where possible, at pre-agreed seams.

Run typechecking regularly, single test files regularly, and the full test suite once at the end.

Once done, commit your work to the current branch.

Then run a separate two-axis review before finishing: use `rust-code-review` (two parallel passes: standards — following `SMELLS.md`/`REVIEW-PASSES.md` and `iced-design/reference/iced.md` for `deskduck-app` UI diffs — and spec) for Rust repos or `code-review` otherwise — never substitute an inline self-check. Commit any fixes on top and re-verify before reporting done.
