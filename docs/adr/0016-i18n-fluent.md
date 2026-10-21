# ADR-0016 : Internationalisation — Project Fluent (`fluent-bundle`), ressources intégrées au binaire

- Statut : Accepté (2026-10-21, décision owner D41 ; applique la partie conservée d'ADR-0006 : FR/EN, anglais par défaut)
- Décideurs : owner (Hugo), solution-architect ; à relire : ui-dev

## Contexte
EF-33 : interface EN (défaut) et FR, bascule à chaud ; 100 % des chaînes UI ont une clé dans les deux langues
(contrôle automatique). D09, ADR-0006 (partie conservée par ADR-0010). Besoins réels : pluriels (« 1 an » / « 2 ans »,
règles CLDR différentes en FR et EN), paramètres nommés (nom de corps, date), aucun réseau (ENF-13), 0 € (ENF-16),
licence permissive (ENF-15, `cargo deny`). Les nombres physiques sont formatés par notre code (unité SI, séparateur
décimal de la langue), pas par la bibliothèque.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. `fluent-bundle` (Project Fluent, Mozilla)** | Format conçu pour la traduction (pluriels CLDR, sélecteurs, variables) ; Apache-2.0 OR MIT ; 0.16.0 (2025-05-22), dépôt actif (dernier push 2026-09-27), ≈ 7,7 M téléchargements récents ; deux bundles en mémoire → bascule à chaud triviale | Pas de 1.0 ; API un peu verbeuse (`FluentArgs`) : enveloppée dans `i18n::Catalog` | https://crates.io/crates/fluent-bundle , https://github.com/projectfluent/fluent-rs , https://projectfluent.org (consultés 2026-10-20) |
| B. `rust-i18n` | Macro `t!` simple, fichiers YAML / TOML / JSON ; MIT ; 4.2.4 (2026-09-29), actif | Gestion des pluriels selon CLDR **NON VÉRIFIÉ** ; macros de compilation qui figent les fichiers dans le crate appelant | https://crates.io/crates/rust-i18n , https://github.com/longbridge/rust-i18n |
| C. Maison : deux tables TOML clé → texte + test de parité | Aucune dépendance | Pluriels et variables à réécrire ; composant maison sans raison | — |

## Décision
**Option A.**

1. Crate `pandora-i18n` : `locales/en/main.ftl`, `locales/fr/main.ftl`, intégrés par `include_str!` (aucune lecture de
   fichier à l'exécution, rien à empaqueter). `Catalog::with_lang` bascule sans redémarrage.
2. Clés : constantes `&str` dans `i18n::keys`, plus `keys::ALL`. Tests : (a) chaque clé de `ALL` existe dans les deux
   fichiers, (b) les deux fichiers ont exactement le même ensemble de messages et d'attributs, (c) analyse sans
   erreur. Règle de revue pour `ui` : aucun littéral affiché ; tout texte passe par `Catalog::tr`.
3. Clé absente à l'exécution : texte `⟦clé⟧` affiché et journalisé, jamais de panique. Les erreurs et avis du noyau
   portent une clé et des arguments (`fn message_key(&self) -> &'static str`, `message_args`, puis
   `HostNotice::Rejected { key, args }` construit par `world` / `app`), jamais un texte : l'UI
   traduit. Une clé lue d'un fichier (`MessageKey(Cow<'static, str>)`) est validée contre `keys::ALL` à l'import
   (ADR-0014).
4. Fonctions de nombre de Fluent non utilisées pour les grandeurs physiques : `ui::format` formate valeur, unité et
   séparateur selon la langue (testé).
5. Les noms propres des corps (recherche EF-10b, FR et EN) sont des messages Fluent comme le reste.

## Conséquences
- Plus facile : contrôle EF-33 automatique ; ajout d'une langue = un fichier `.ftl` (hors périmètre).
- Plus difficile : syntaxe Fluent à connaître (ui-dev).
- Risque : dépendances transitives (`intl_pluralrules`, `unic-langid`…) à passer dans `cargo deny` en L0 ; licences
  transitives **NON VÉRIFIÉ** à ce stade.
