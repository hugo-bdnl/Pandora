---
name: writing-adr
description: Write an Architecture Decision Record in docs/adr/ using the project template (MADR-style). Use for any significant technical decision - stack, module boundaries, data formats, physics model choice, rendering approach.
argument-hint: "[decision title]"
---

# Writing an ADR

1. List `docs/adr/` to find the next number and read the ADRs related to the topic.
2. Create `docs/adr/NNNN-<kebab-title>.md` with the template below. Write in French.
3. Status is `Proposé` until the owner accepts; then `Accepté` with the date. A replaced ADR becomes
   `Remplacé par ADR-NNNN`; never delete or rewrite an accepted ADR.
4. Add the ADR to the table in `docs/adr/README.md`.

```markdown
# ADR-NNNN : <titre>

- Statut : Proposé | Accepté (AAAA-MM-JJ) | Remplacé par ADR-NNNN
- Décideurs : owner (Hugo), <agents consultés>

## Contexte
Le problème et les contraintes qui forcent la décision (exigences, budgets, ADR liés).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|

## Décision
L'option retenue, en une phrase, puis les détails nécessaires.

## Conséquences
Ce qui devient plus facile, plus difficile, les risques et comment on les suit.
```

Keep it under one screen when possible. Cite sources; mark unverified claims **NON VÉRIFIÉ**.
