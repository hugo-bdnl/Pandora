# T-E2 phase 1 : build incrémental (CA-12), mesures INDICATIVES

Machine partagée (l'owner joue en parallèle) : temps bruités, aucun PASS/FAIL absolu. HEAD 52cdec1, rustc 1.99.0, 12 coeurs.
Mesure : `tools/harness/buildmeasure.py` (touch_comment / touch_instruction sur l'ancre `// qa-touch` de ias15.rs), un répertoire
cible dédié par configuration (D:/tgt/*), amorce puis N répétitions ; fichier restauré après chaque série.

## Diagnostic (`cargo build --timings`, modification de l'ancre)
Unités recompilées : pandora-sim 0,57 s, pandora-content et pandora-world 0,31 s (en parallèle), pandora-app lib 1,69 s,
pandora-app bin (compilation + édition de liens) 1,50 s ; total 3,9 s. Aucune cascade : sim -> world/content -> app seulement.
Le temps part dans app (lib + lien), pas dans le codegen de sim (opt-level 2 sur un seul crate, rapide).

## Résultats de base (profil actuel, inchangé)
- (a) commentaire : 4,2 / 3,1 / 3,1 puis 3,9 / 3,0 / 3,0 / 3,0 / 3,0 s (1re répétition plus lente après amorce) ; médiane 3,0 s
- (b) instruction : 3,2 / 3,2 / 3,2 puis 3,0 / 3,0 / 3,0 / 3,1 / 3,1 s ; médiane 3,0-3,1 s
Soit environ 5 fois sous le seuil de 15 s. L'écart avec les 31 s du prototype vient de la structure en crates actuelle.

## Réglage essayé : éditeur de liens rust-lld (fourni avec la toolchain, sans installation)
`CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=rust-lld`, alterné avec la base :
- (a) 4,6 / 2,6 x4 puis 3,7 / 2,7 / 2,7 / 2,6 / 2,7 s ; médiane 2,6-2,7 s
- (b) 2,8 / 2,7 / 2,7 / 2,7 / 2,8 puis 2,8 / 3,0 / 2,8 / 2,9 / 2,7 ; médiane 2,7-2,8 s
Gain d'environ 0,3 s (10 %), dans le bruit de l'ensemble ; non retenu (voir ci-dessous). Non essayés faute de besoin :
codegen-units, opt-level par paquet, split-debuginfo.

## Décision : aucun changement de `[profile.*]` ni de `.cargo/config.toml`
Pourquoi : CA-12 est déjà satisfait avec une grande marge (3 s contre 15 s) ; toucher opt-level (dev 2, test 3) risquerait la marge
CA-01 et les tests numériques/hachage D7 sans gain nécessaire ; le gain de rust-lld (0,3 s) ne justifie pas une dépendance
de configuration supplémentaire. Effet estimé sur CA-01 : nul (aucune modification). Si l'owner veut quand même le gain,
ajouter dans `.cargo/config.toml` `[target.x86_64-pc-windows-msvc] linker = "rust-lld"` (sans effet sur la génération flottante).

## Vérifications (arbre inchangé)
- `cargo nextest run --workspace --locked` (cible neuve D:/tgt/nx, machine bruitée) : 419 passés, 1 ignoré ; 3 min 09 s au total
  (compilation comprise), tests seuls 19,9 s. Marge indicative vs 5 min : ~110 s.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` : propre. `cargo fmt --check` : propre.

## Protocole officiel proposé (machine au repos, rien d'autre en cours)
CA-12 : `python tools/harness/cli.py build --reps 5 --target-dir <dossier neuf>` sur arbre propre, 3 séries ; reporter les médianes (a) et (b).
CA-01 : clone propre (`git clone` dans un dossier neuf, cache cargo des dépendances déjà téléchargé ou non, à noter), puis
`time cargo nextest run --workspace --locked` avec cible vide, 3 exécutions (supprimer `target` entre chaque), reporter la plus lente.
Prérequis : `cargo install cargo-nextest cargo-deny --locked`, aucun autre processus lourd.
