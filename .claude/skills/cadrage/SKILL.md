---
name: cadrage
description: Project framing workflow - interview the owner on the hard decisions, then have the product owner write the framing documents in docs/00-cadrage/. Run once at project start, or to reframe a release.
disable-model-invocation: true
argument-hint: "[optional focus, e.g. 'release 2']"
---

# Cadrage

Focus: $ARGUMENTS

## 1. Prepare (parallel, in one message)

- `product-owner`: draft the list of framing questions grouped by theme, with your recommended answer for
  each, from `CLAUDE.md`, the owner's initial briefs in `docs/00-cadrage/brief.md` and
  `docs/00-cadrage/brief-v2-univers.md`, and the current `docs/00-cadrage/vision.md`.
- `astrophysicist`: list the physics scope options (bodies, forces, collision models, relativity, time
  span, accuracy targets) with cost and a recommendation.
- `solution-architect`: list the stack options (engine, physics runtime)
  with trade-offs and a recommendation. No ADR yet.

## 2. Interview the owner

Ask only what needs the owner (skill `decision-request`), at most 4 questions per AskUserQuestion call,
hardest and most structuring first: target platform and hardware, first release scope, realism vs
performance targets, order and split of the stages E1-E10, constraints (budget, licences,
deadline). Dig into the hard parts the owner may not have considered. Stop when the scope of release 1
is unambiguous.

## 3. Write the framing documents

`product-owner` writes in `docs/00-cadrage/`, in French:

| File | Content |
|---|---|
| `vision.md` | Vision, target users, what makes it different from NASA Eyes |
| `perimetre.md` | In / out / later scope, releases roadmap |
| `exigences.md` | Functional and non-functional requirements with IDs (EF-xx, ENF-xx), measurable |
| `risques.md` | Risks, likelihood, impact, mitigation |
| `decisions-owner.md` | Each owner answer from the interview, dated |

## 4. Close

- `solution-architect` turns the structuring choices into ADRs (status `Proposé`) for owner acceptance.
- Update `docs/STATUS.md`: phase = Conception, next steps.
