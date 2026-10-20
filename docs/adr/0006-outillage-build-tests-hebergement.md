# ADR-0006 : Outillage — TypeScript strict, Vite, Vitest, Playwright, hébergement statique, i18n FR/EN

- Statut : Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (2026-10-20) : outillage web et hébergement
  remplacés ; i18n FR/EN, écran de crédits et tests visuels sur la machine de référence conservés
- Décideurs : owner (Hugo), orchestrateur, solution-architect

## Contexte
Application web statique (ADR-0001), physique en TypeScript testable sans GPU (ADR-0002), budget 0 €,
qualité avant délai, preuve exigée pour tout « terminé » (règle projet). UI en français et anglais dès la
R1, anglais par défaut.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| Vite + Vitest + Playwright | Vitest partage la config Vite ; Playwright pilote Chromium/Firefox/WebKit et fait des captures | Tests visuels WebGL instables selon GPU/pilotes ; WebGPU headless donne des captures noires | https://vite.dev/ ; https://vitest.dev/ ; https://playwright.dev/ ; https://vgpu.labs.vercel.dev/guides/browser-testing |
| Webpack + Jest + Cypress | Très répandus | Config plus lourde ; Jest avec ESM/TS moins direct ; Cypress limité sur WebKit | https://jestjs.io/ ; https://docs.cypress.io/ |
| Hébergement statique (GitHub Pages / Cloudflare Pages) vs serveur | Gratuit, aucun backend à sécuriser | Pas de calcul côté serveur (non requis : ADR-0004) | https://pages.github.com/ ; https://pages.cloudflare.com/ |

## Décision
TypeScript en mode `strict`, build Vite, tests unitaires et d'intégration Vitest (noyau physique en Node,
sans GPU), E2E et tests visuels Playwright (captures en WebGL, navigateur headed), hébergement statique
sur GitHub Pages ou Cloudflare Pages, i18n FR/EN dès la R1 (anglais par défaut).

- Tests visuels : machine et navigateur de référence fixés, tolérance de comparaison d'image explicite.
- Aucune chaîne affichée codée en dur : clés de traduction ; bibliothèque i18n choisie à
  l'implémentation (**NON VÉRIFIÉ** : aucune comparaison faite à ce stade).
- Écran de crédits pour les textures CC BY 4.0 (`assets/LICENSES.md`).
- Emballage bureau (Tauri) envisageable plus tard, par un nouvel ADR.

## Conséquences
- Plus facile : boucle de dev rapide, couverture du noyau en CI sans GPU, déploiement gratuit.
- Plus difficile : tests visuels en CI sans GPU ; ils tournent sur la machine de référence.
- Risque : choix de l'hébergeur final et limites (taille, bande passante) à vérifier avant mise en ligne.
