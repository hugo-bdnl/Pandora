# ADR-0012 : Provenance portée par chaque grandeur et chaque objet, sources dans une table

- Statut : Accepté (2026-10-21, décision owner D41 ; révision 2 après revue adverse : M4, M5, M10)
- Décideurs : owner (Hugo), solution-architect ; à relire : astrophysicist, physics-dev, ui-dev

## Contexte
ENF-24 : chaque objet et chaque grandeur physique porte une provenance (réel + source, dérivé + modèle et entrées,
généré + graine et version, créé, modifié + événement, estimé, spéculatif) ; la valeur d'origine d'une grandeur
modifiée reste consultable ; après modification puis annulation, provenance et valeur d'origine sont restaurées.
EF-44 affiche un badge sur 100 % des valeurs du panneau, FR/EN. ENF-12 : toute donnée cite sa source. D27 : une
création hors lois connues est marquée « hors domaine ». Liés : ADR-0011 (grandeurs typées), ADR-0005 (annulation
par snapshot).

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. `enum Provenance` dans chaque `Quantity` et chaque `Object` ; sources internées dans une `SourceTable` (`SourceId`)** | Impossible d'avoir une grandeur sans provenance (le type l'exige) ; annulation gratuite (le snapshot du magasin la contient) ; sources écrites une fois | Quelques dizaines d'octets par grandeur (≈ 10⁴ objets × 4 grandeurs : < 2 Mo) | ENF-24 |
| B. Provenance par objet seulement | Plus léger | ENF-24 exige la grandeur (masse modifiée, rayon dérivé de la masse : deux provenances sur un même objet) : échoue | — |
| C. Table latérale `(ObjectId, PropertyKey) → Provenance` | Grandeurs nues dans le chemin des valeurs | Deux structures à garder cohérentes à chaque événement ; une omission donne une grandeur sans provenance que seul un test détecte | — |

## Décision
**Option A.** Variantes et contenu :

| Variante | Contenu | Exemple E1.1 |
|---|---|---|
| `Real` | `SourceId` → `Source` (citation, URL, date d'extraction, licence) | GM de la Terre (Horizons, constantes DE440) |
| `Derived` | `ModelId` + grandeurs d'entrée (`QuantityRef`) | rayon après changement de masse à densité constante (EF-17) ; état courant d'un corps (modèle de la région, ADR-0013) |
| `Generated` | générateur, version, graine | objets de `procgen` (tests ENF-23) |
| `Created` | `EventId` de l'apparition | masse saisie d'un météore (EF-21) |
| `Modified` | `EventId` + valeur d'origine `Arc<Original>` : `Original::Quantity` (grandeur avec sa provenance) ou `Original::State` (vecteur d'état à t_e, instant t_e, provenance antérieure) | masse de la Terre après EF-16 ; position ou vitesse après EF-16 |
| `Estimated` | `ModelId` | débris (EF-29), régime de collision (EF-28) |
| `Speculative` | `ModelId` + motif (clé i18n) | valeur extrapolée hors du domaine d'une relation (D27, EF-19) |

- Les sources sont dans `data/sources.json`, chargé et validé par `data` (champ vide → refus : ENF-12, CA-29).
- **État dynamique** : `Object.state_provenance` porte la provenance de l'état à l'ancre : `Real` (éphémérides),
  `Created` (apparition), puis `Modified { event, Original::State }` quand un événement applique `Change::SetState`
  (le noyau l'écrit, pas le type d'événement). L'état courant n'est pas stocké à chaque pas : le panneau affiche
  `state_provenance` et le modèle de propagation de la région (`SelectedState.model`, badge « dérivé »).
- Les motifs de `Speculative` et les titres de rapport sont des `MessageKey(Cow<'static, str>)` : constantes du code,
  ou chaînes lues d'un scénario et validées contre `i18n::keys::ALL` à l'import (ADR-0014).
- Une modification successive chaîne les `Modified` ; l'origine première reste accessible par `origin()`.
- Le badge affiché est `Provenance::badge()` ; libellés FR/EN dans `i18n` ; contrôle « 100 % des valeurs avec
  badge » fait par un test de `ui` sur la scène de référence.

## Preuves, par lot
- **P7** (appels directs) : `with_property` produit `Modified` avec l'original ; restauration du magasin d'un
  snapshot → provenance et valeur d'origine revenues ; 100 % des objets et grandeurs de la scène de référence avec
  provenance non vide.
- **P5** (chemin par événement, CA-53) : EF-16 sur la masse puis sur la position de la Terre, puis annulation
  EF-15 → `properties` et `state_provenance` identiques à l'avant (comparaison des valeurs sérialisées).
- **U2** : badge sur 100 % des valeurs du panneau, FR/EN (CA-53, volet UI).

## Conséquences
- Plus facile : CA-53 se teste sur des valeurs ; l'annulation restaure tout sans code
  dédié.
- Plus difficile : chaque fonction de `content` qui calcule une grandeur doit produire sa provenance (revue).
- Risque : « spéculatif » couvre ici le « hors domaine » de D27 ; si l'owner veut les distinguer à l'écran, une
  variante s'ajoute (changement de noyau, ADR) — à confirmer à la revue d'U2.
