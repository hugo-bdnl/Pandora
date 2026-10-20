# ADR-0007 : Transport d'état Worker → rendu par `ArrayBuffer` transférables ; hébergement Cloudflare Pages

- Statut : Accepté (2026-10-11) ; remplacé par ADR-0010 (2026-10-20) : ni navigateur ni hébergement
- Décideurs : owner (Hugo), solution-architect, orchestrateur

## Contexte
Le Worker de simulation (ADR-0002) envoie au thread principal, à 60 Hz, les positions float64 des corps et
des masses-tests : ≈ 240 Ko par frame sur la scène R1 (14 corps + 10⁴ masses-tests), ≈ 15 Mo/s. Budget :
latence p99 ≤ 2 ms, gestionnaire `onmessage` ≤ 2 ms (critère M1, [budget-performance.md](../architecture/budget-performance.md)).
`SharedArrayBuffer` (SAB) n'est disponible que si la page est isolée cross-origin (en-têtes COOP/COEP).
ADR-0006 laisse l'hébergeur ouvert (GitHub Pages ou Cloudflare Pages), budget 0 €. Le dépôt
`hugo-bdnl/Pandora` est **privé** (`gh repo view`, 2026-10-11). Le repli 1 d'ADR-0001 (WASM) exigerait
aussi SAB s'il est multithread (pthreads Emscripten).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| A. `postMessage` + `ArrayBuffer` transférables, pool de tampons en anneau rendus au Worker | Zéro copie ; aucun en-tête HTTP ; marche sur tout hébergeur | Un message par frame ; protocole de restitution des tampons | https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API/Transferable_objects |
| B. SAB + `Atomics` (double tampon partagé) | Ni copie ni message ; nécessaire pour WASM multithread | Exige COOP/COEP ; COEP bloque toute ressource cross-origin sans CORP/CORS | https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer#security_requirements ; https://emscripten.org/docs/porting/pthreads.html |
| Hébergeur GitHub Pages | Intégré au dépôt ; 1 Go par site, 100 Go/mois (souples) | **Dépôt privé : plan payant requis** (GitHub Free = « GitHub Pages in public repositories ») ; prix de Pro **NON VÉRIFIÉ** (page tarifs muette) ; pas d'en-têtes personnalisés (contournement par service worker) | https://docs.github.com/en/get-started/learning-about-github/githubs-plans ; https://docs.github.com/en/pages/getting-started-with-github-pages/github-pages-limits ; https://github.com/orgs/community/discussions/13309 |
| Hébergeur Cloudflare Pages (gratuit) | Dépôts privés pris en charge (« Both private and public repositories are supported ») ou Direct Upload depuis la CI sans lier le dépôt ; en-têtes personnalisés par fichier `_headers` (100 règles) ; 500 builds/mois, 20 000 fichiers, 25 Mio par fichier | Compte Cloudflare à créer ; bande passante non chiffrée dans la doc officielle (« illimitée » : **NON VÉRIFIÉ**) ; COOP/COEP non illustrés dans la doc, mécanisme générique **non testé** | https://developers.cloudflare.com/pages/get-started/git-integration/ ; https://developers.cloudflare.com/pages/configuration/headers/ ; https://developers.cloudflare.com/pages/platform/limits/ ; https://developers.cloudflare.com/pages/get-started/direct-upload/ |

## Décision
Transport par **`ArrayBuffer` transférables en anneau** (option A) ; hébergement sur **Cloudflare Pages**
(plan gratuit), ce qui garde l'option B ouverte sans coût.

- L'information « dépôt privé » **ne change pas** le choix du transport : A reste recommandé parce qu'il ne
  dépend d'aucun en-tête et que son coût est mesurable au prototype (M1).
- Elle **tranche l'hébergeur** : GitHub Pages imposerait un plan payant (contraire au budget 0 €) ou de
  rendre le dépôt public, et ne permettrait jamais SAB. Cloudflare Pages est gratuit avec dépôt privé et
  sait servir COOP/COEP. Ce choix complète ADR-0006 (qui citait les deux) sans le contredire.
- Bascule vers B seulement si M1 échoue (p99 > 2 ms) ou si le repli WASM multithread est déclenché ;
  `bridge.StateBuffer` cache le mécanisme : la bascule ne touche que `bridge` et `sim-worker`.
- Le prototype sert déjà COOP/COEP sur un déploiement de test Cloudflare pour vérifier
  `self.crossOriginIsolated === true` (lève le NON VÉRIFIÉ ci-dessus).

## Conséquences
- Plus facile : aucune contrainte d'en-tête en R1 ; déploiement gratuit depuis un dépôt privé ; SAB et WASM
  multithread restent possibles par un simple fichier `_headers`.
- Plus difficile : restitution des tampons (si le thread principal ne les rend pas, le Worker alloue ;
  compteur exporté par `PerfProbe`) ; dépendance à un compte Cloudflare (déploiement par CI, secret
  `CLOUDFLARE_API_TOKEN` en variable d'environnement de CI, jamais dans le dépôt).
- Risque : limite de 25 Mio par fichier ; tenue par le découpage des éphémérides par année (≈ 0,25 Mo
  par fichier, [c4-contexte-conteneurs.md](../architecture/c4-contexte-conteneurs.md)) et des textures KTX2.
- Alternative laissée à l'owner : rendre le dépôt public rendrait GitHub Pages gratuit, sans SAB.
