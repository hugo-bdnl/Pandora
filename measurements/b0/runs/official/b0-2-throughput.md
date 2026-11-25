## B0-2 : débit

- Machine (`PANDORA_MACHINE`) : PC owner : Ryzen 5 5500, RX 6700, Windows 11 Pro
- Commit : `505303a3b`
- Processeurs logiques visibles : 12
- Profil : release

J2 de la Terre et de Mars sur les masses-tests (D113) non porté par le prototype : coût final prouvé par CA-150.

| Configuration | Fils | Débit médian (an/s) | Débit minimal (an/s) | Débit maximal (an/s) | Global (s/an) | Sous-systèmes (s/an) | Masses-tests (s/an) | Autre (s/an) | Verdict (ENF-05 >= 1 an/s, médiane) |
|---|---|---|---|---|---|---|---|---|---|
| E1.1 (référence, sans lunes) | 1 | 2.177 | 2.171 | 2.181 | 0.008 | 0.000 | 0.451 | 0.000 | (référence) |
| E1.2 (12 lunes, P-B) | 1 | 1.205 | 1.198 | 1.205 | 0.008 | 0.330 | 0.484 | 0.001 | PASS |
| E1.1 (référence, sans lunes) | 6 | 8.239 | 7.851 | 8.481 | 0.009 | 0.000 | 0.112 | 0.000 | (référence) |
| E1.2 (12 lunes, P-B) | 6 | 3.180 | 3.177 | 3.197 | 0.009 | 0.178 | 0.118 | 0.001 | PASS |
