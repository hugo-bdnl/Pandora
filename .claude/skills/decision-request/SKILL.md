---
name: decision-request
description: Format for escalating a major decision to the project owner - options, trade-offs, a recommendation, then AskUserQuestion. Use whenever a choice on scope, stack, realism vs performance, licensed assets or anything hard to reverse must go to the owner.
user-invocable: false
---

# Escalating a decision to the owner

The owner only makes major decisions and expects to decide in under two minutes.

1. **Check first.** Grep `docs/adr/` and `docs/00-cadrage/` for the topic. If a decision exists, say
   "already decided by ADR-NNNN" and only offer to supersede it with a concrete reason.
2. **Frame it in French**, in this order:
   - **Contexte** (2-3 lines): what forces the decision now.
   - **Options** (2 to 4): a table with impact on realism, performance, cost/effort, reversibility.
   - **Recommandation**: one option and why, in one or two sentences.
   - **Ce qui se passe ensuite** for the recommended option.
3. **Ask** with AskUserQuestion: the recommended option first with "(Recommandé)", one question per
   decision, at most 4 questions in one call.
4. **Record** the answer: an ADR for architecture (skill `writing-adr`, status `Accepté` with the date), or the
   framing docs for scope; then update `docs/STATUS.md`.

Never ask an open question ("what do you want?"). Never bundle a minor technical choice into the
request: decide those yourself and note them.
