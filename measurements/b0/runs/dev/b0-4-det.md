## B0-4 : déterminisme

- Machine (`PANDORA_MACHINE`) : **non renseignée : mesure non officielle**
- Commit : `e8f70e4d7` (arbre modifié : mesure non officielle)
- Processeurs logiques visibles : 12
- Profil : release

| Configuration | Fils | Hachage global | Hachage sous-systèmes | Hachage masses-tests | Hachage de l'ensemble | Identique au cas 1 fil |
|---|---|---|---|---|---|---|
| avec sous-systèmes | 1 | ddd416470cb15d2e | 53a0d610ef6d1356 | d3ff6c4b56fa4c60 | 7e38a688a9703aab | (référence) |
| avec sous-systèmes | 2 | ddd416470cb15d2e | 53a0d610ef6d1356 | d3ff6c4b56fa4c60 | 7e38a688a9703aab | oui |
| avec sous-systèmes | 3 | ddd416470cb15d2e | 53a0d610ef6d1356 | d3ff6c4b56fa4c60 | 7e38a688a9703aab | oui |
| avec sous-systèmes | 6 | ddd416470cb15d2e | 53a0d610ef6d1356 | d3ff6c4b56fa4c60 | 7e38a688a9703aab | oui |
| global d'E1.2 sans masses-tests, avec sous-systèmes | 1 | d309a17cb9c1ff91 | - | - | - | - |
| global d'E1.2 sans masses-tests, sous-systèmes retirés | 1 | d309a17cb9c1ff91 | - | - | - | global identique à le cas avec |

Verdict B0-4 : PASS (2000 masses-tests, 1 an).
