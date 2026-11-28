---
name: loc-reduction-pass
description: Reduce the line count of a healthy codebase (no compiler or clippy warnings) without a behavior change. Use when the user asks to shrink, dedupe, or simplify code across a whole repository, not one diff. Covers the scout fan-out, the edit method that keeps the refactor safe, and the proof steps.
---

# Line-count reduction pass

When lints are clean, the compiler finds no dead code. The savings are in
structural duplication that only a full read finds. This procedure found and
removed ~350 lines from Hangar (27k lines) with zero behavior change.

## Steps

1. **Prove the baseline first.** Run the tests and clippy. Record the line
   count (`find src -name '*.rs' | xargs wc -l | tail -1`). Do not start from
   a red suite.
2. **Fan out read-only scouts.** Launch 2-3 Explore agents in parallel, one
   per code area (UI, core logic, CLI/ops). Tell each one:
   - the exact file list;
   - that lints are clean, so look for structural duplication: near-identical
     functions or match arms, hand-written field lists a `derive` covers,
     copy-pasted widget or handler scaffolding, twin helpers across layers;
   - report every instance as file:line, the helper shape in one sentence,
     and the estimated net lines saved;
   - a floor (>= 10 net lines) and "do NOT edit".
3. **Triage the reports.** Skip candidates the scout flags with a behavior
   caveat (different error text, a performance note, state that mutates while
   a dialog is open). A scout saying "identical except X" is a claim: read
   both sites before merging them.
4. **Edit with assert-guarded replacements.** For many mechanical edits, use
   a python script of `assert old in s` + `s.replace(old, new)` pairs. The
   assert makes a stale or mistyped block a loud failure instead of a silent
   no-op. Compile after each file cluster, not after twenty files.
5. **Watch the invariants.** A `derive` is only equal to the manual impl when
   an invariant holds (example: `IStr` None iff empty). Find every
   constructor and state the invariant in a comment at the derive.
6. **Prove the result.** Tests, clippy with zero warnings, and the project's
   end-to-end check (for Hangar: hangar-isolated-verify, which runs the real
   window self-test and screenshots). A UI refactor needs the screenshot
   check: tests do not draw buttons.

## Traps hit in practice

- Dropping a field from a struct literal only works when the literal has a
  `..Default::default()` tail; a full literal fails to compile.
- An or-pattern over enum variants cannot rebuild the original variant; match
  on `&mut e` and mutate the inner string in place instead.
- Deleting a shared fn leaves stale `use` lines in sibling modules; let the
  compiler list them, do not grep first.
- `find_map(...).and_then(parse)` and `first_match.then_parse` differ when a
  line matches the regex but fails the parse; only merge them when the regex
  guarantees the parse succeeds.
