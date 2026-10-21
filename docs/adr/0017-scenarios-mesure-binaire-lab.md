# ADR-0017 : Scénarios de mesure dans un binaire séparé `pandora-lab` ; profilage Tracy hors du build livré

- Statut : Accepté (2026-10-21, décision owner D41 ; répond au point P-4 de la spec 003 ; révision 2 après revue adverse, M1 et M9)
- Décideurs : owner (Hugo), solution-architect ; à relire : render-dev, qa-engineer

## Contexte
Spec 003 § 4 : les scénarios `path`, `jitter`, `zfight`, `drawcalls`, `stars` sont portés à l'identique de la spec
002 § 4.3 à 4.5, **hors de l'interface produit** ; ils servent à CA-10, CA-11, CA-13, CA-14, CA-67, CA-85. Les entrées
E1 à E4 (T-E1 à T-E4) suivent R0 et précèdent toute fonctionnalité : elles ne peuvent attendre ni P2 (données) ni P4
(fil de simulation). CA-64 : aucun objet de `procgen` ni galaxie factice dans le rendu produit. Les mesures de produit
(CA-81, CA-82, CA-86) se font sur le dossier portable (D37). CA-11 exige des zones Tracy nommées ; CA-12 mesure le
build incrémental du binaire de l'application.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Binaire `pandora-lab` (crate `lab`) qui appelle `pandora_app::run` avec un `Driver` ; produit `pandora` sans scénario** | Produit sans code de mesure ni objet de test (CA-64 vérifiable par recherche) ; même boucle de frame, même rendu : ce qui est mesuré est le code du produit | Un second binaire à relier : à exclure de la mesure CA-12 | Cargo, cibles `[[bin]]` : https://doc.rust-lang.org/cargo/reference/cargo-targets.html |
| B. Option cachée du produit (`pandora.exe --scenario path`) | Un seul binaire, le plus simple | Code de test et objets synthétiques livrés à l'utilisateur ; option « cachée » = interface quand même | — |
| C. Fonctionnalité Cargo `lab` sur le binaire produit | Code absent du build normal | Le code des scénarios est mêlé au produit ; l'unification des fonctionnalités dans un workspace peut l'activer dans le build produit sans le vouloir | https://doc.rust-lang.org/cargo/reference/features.html#feature-unification |

## Décision
**Option A.**

1. `pandora-app` = bibliothèque (boucle, fenêtre, pont monde → rendu, métriques) + binaire `pandora`. Il expose
   `run(AppConfig, Option<Box<dyn Driver>>)`.
2. **Avec un `Driver`, `run` ne charge pas `data/`, ne crée ni `World` ni fil de simulation** : l'état affiché vient
   de `Driver::frame_state()` (un `FrameState` construit par `lab`), la caméra et les objets de test de
   `Driver::update()`. Les mesures T-E1 à T-E4 et CA-10, CA-11, CA-13, CA-14, CA-67 tournent donc dès R0, sans P2 ni
   P4. `path` et `jitter` animent les corps avec `sim::runner` sur la fixture du prototype
   (`crates/lab/fixtures/scene-r1.json`) ; `zfight`, `drawcalls`, `stars` n'ont pas besoin de physique.
3. `pandora-lab` ne dépend pas de `procgen` ni de `world` (types ré-exportés par `app`) ; il n'est jamais copié
   dans le dossier portable.
4. Le produit garde seulement des options de diagnostic sans effet sur le rendu : `--metrics DIR` (`frames.csv`,
   `run.json`), `--present-mode`, `--validation`, `--force-no-adapter` (test d'EF-34b), `--root`.
5. **Profilage** : `tracy-client` (0.19.0, MIT / Apache-2.0, https://crates.io/crates/tracy-client , consulté le
   2026-10-20) est optionnel, derrière la fonctionnalité `profiling` de `pandora-app` et `pandora-render`. Aucun
   `Cargo.toml` ne l'active ; seul `--features profiling` en ligne de commande le fait (pas d'unification
   involontaire). Le build livré (dossier portable) est construit sans, et le script d'empaquetage le vérifie.
6. **Quel build pour quelle mesure** : CA-11 et CA-80 (attribution Tracy) sur le build `profiling` ; CA-10, CA-12,
   CA-13, CA-14, CA-67, CA-85 sur le build release sans profilage ; CA-81, CA-82, CA-86 sur le dossier portable.
   Le surcoût de Tracy en l'absence de client connecté n'est pas mesuré (**NON VÉRIFIÉ**) : Q3 consigne le fps de
   la scène de référence avec et sans `profiling`.
7. CA-12 mesure `cargo build -p pandora-app --bin pandora` (W-4 de [workspace-e1.1.md](../architecture/workspace-e1.1.md)).

## Conséquences
- Plus facile : recherche CA-64 limitée au produit ; entrées E1 à E4 indépendantes de la chaîne physique (sauf
  `sim::runner`, porté en P1, pour `path` et `jitter`).
- Plus difficile : `Driver` est une interface publique d'`app` à garder stable pendant E1.1.
- Risque : si un scénario a besoin d'un accès que `Driver` n'offre pas, extension de `Driver` sur demande à
  l'orchestrateur (`driver.rs` appartient à R0, workspace-e1.1.md § 3).
