---
name: feature-pipeline
description: End-to-end delivery pipeline for one feature of Pandora, from spec to validated merge request - which agent does what, in what order, with which gate. Use when the orchestrator starts a feature that spans more than one domain.
argument-hint: "[feature description or spec path]"
---

# Feature pipeline

Feature: $ARGUMENTS

Run the stages in order. Each stage has a gate; do not start the next stage until the gate passes.
Skip a stage only when it clearly does not apply (e.g. no physics involved), and say so in STATUS.

| # | Stage | Agent | Output | Gate |
|---|---|---|---|---|
| 1 | Spec | `product-owner` | `docs/specs/NNN-<slug>.md` | Every acceptance criterion is measurable |
| 2 | Physics model | `astrophysicist` | `docs/physics/<topic>.md` | Sources cited, tolerances numeric |
| 3 | Design | `solution-architect` | ADR if needed, file ownership map | No conflict with accepted ADRs |
| 4 | Owner decisions | orchestrator | `decision-request` | Only if stages 1-3 raised major questions |
| 5 | Tests first | implementing dev agent (`physics-dev` / `render-dev` / `ui-dev`) | Failing tests mapped to criteria, in the crate it owns | Tests run and fail for the right reason; the orchestrator has read them against the criteria |
| 6 | Implementation | `physics-dev` / `render-dev` / `ui-dev` | Code on a feature branch | Tests pass; evidence returned |
| 7 | Review | one `reviewer` pass (+ `astrophysicist` only if `docs/physics/`, a constant or a tolerance changed) | Findings list | No blocker or major left open; a second pass checks only the fix of a blocker |
| 8 | Validation | `qa-engineer` (cross-crate, visual, performance) | `docs/specs/NNN-<slug>.validation.md` | All criteria PASS with evidence |
| 9 | Docs | `tech-writer` | Updated docs | Docs describe what was validated |
| 10 | Close | orchestrator | Commit(s), STATUS update | Owner approves push / merge |

## Parallelism

- Stages 1 and 2 can run in parallel when the physics topic is already known.
- In stage 6, launch dev agents in parallel only if the ownership map gives them disjoint files.
- Stage 7 reviewers run in parallel.
- Agents run tests with `cargo nextest run -p <crate> --locked`; the orchestrator runs the lot or full gate
  (`.claude/agents/orchestrator.md`, "How you verify") once at stage 10.

## Loops

- A failed gate goes back to the stage that owns the defect, with the evidence in the brief.
- After two failed attempts on the same gate, stop and reassess the approach before a third.
