# ADR-0011 : Modèle d'objets extensible — catégories enregistrées, grandeurs typées, magasin immuable

- Statut : Accepté (2026-10-21, décision owner D41 ; révision 2 après revue adverse : M7, M10)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, ui-dev

## Contexte
ENF-25 : une nouvelle catégorie d'objet (galaxie, terrain, biosphère) s'ajoute par un module, 0 ligne de noyau
modifiée, et elle est sauvegardée, rechargée, sélectionnable et soumise aux événements (CA-54). Liés : ENF-09
(événements sur toute catégorie, ADR-0005), ENF-24 (provenance par grandeur, ADR-0012), ENF-22 (régions,
ADR-0013), EF-44 (panneau : chaque valeur avec badge), ENF-08 (déterminisme : aucun ordre de table de hachage,
règle 4 d'ADR-0010). Le chemin chaud (IAS15, 10⁴ masses-tests) travaille sur des tableaux `f64` contigus et ne doit
pas payer l'extensibilité.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| A. `enum` Rust fermé des catégories | Le plus simple ; exhaustivité vérifiée par le compilateur | Ajouter une catégorie modifie l'`enum` et tous les `match` du noyau : ENF-25 échoue par construction | — |
| B. ECS (`hecs`, `bevy_ecs`) | Éprouvé, composition par composants | L'UI générique (panneau, badges) exige une réflexion sur les composants (`bevy_reflect`) ; provenance par grandeur à ajouter quand même ; sérialisation des composants à câbler type par type ; ordre d'itération à prouver déterministe | https://docs.rs/hecs , https://docs.rs/bevy_ecs |
| **C. Registre de catégories (`trait Category`) + objet = catégorie + table de grandeurs typées (`BTreeMap<PropertyKey, Quantity>`) ; magasin immuable partagé par `Arc`** | Catégorie = un fichier qui implémente `Category` et s'enregistre ; panneau, sauvegarde, événements génériques par clé ; provenance portée par chaque `Quantity` ; ordre déterministe (`BTreeMap`, `ObjectId`) ; snapshot du magasin = copie d'un `Arc` | Composant maison (≈ 300 lignes) ; contrôle des types à l'exécution (unités, bornes) plutôt qu'à la compilation | Patron *registry* ; contrat [contrat-api-e1.1.md](../architecture/contrat-api-e1.1.md) § `pandora-model` |

## Décision
**Option C.** Raison du composant maison : aucune bibliothèque ne fournit à la fois provenance par grandeur,
énumération générique pour l'UI et ordre déterministe sans réflexion lourde.

1. `Object` = `ObjectId` (u64, jamais réutilisé), `CategoryId`, nom, `RegionId`, provenance de l'objet, grandeurs.
   La catégorie déclare ses `PropertySpec` (clé, unité SI, obligatoire, modifiable, bornes) ; `validate` les
   vérifie à chaque ajout ou modification (valeur finie, unité, bornes).
2. La catégorie déclare aussi son rôle dynamique (`Massive`, `TestMass`, `Static`) et un indice de rendu
   (`RenderHint`) : `world` et le rendu traitent tout objet par ces deux champs, sans connaître la catégorie.
3. Deux couches : le **magasin** (`ObjectStore`, chemin lent, modifié seulement par des événements) et les
   **tableaux d'intégration** de chaque région (chemin chaud, dans `sim`), reliés par `ObjectId ↔ indice local`.
   Les positions et vitesses courantes ne sont pas dans le magasin ; `world` les lit dans la région.
4. Le magasin est immuable : `with_object`, `without`, `with_property` rendent un nouveau magasin qui partage les
   objets inchangés (`Arc<Object>`). Un snapshot ou une copie pour l'UI coûte un `Arc`.
5. Mécanisme dans `pandora-model` (noyau) ; catégories livrées dans `pandora-content` ; enregistrement unique
   dans `content::builtin()`. La sauvegarde écrit `category` par son identifiant texte ; à l'import, une catégorie
   inconnue du registre est refusée avec message (ADR-0014).
6. **Étoiles du ciel (EF-43) hors du magasin** : table statique `data::StarCatalog` (chaque étoile pointe vers le `SourceId` de son catalogue),
   sélectionnable par `Selection::Star` et affichée avec sa source (EF-44). Raison : environ 5 × 10⁵ étoiles en `Object`
   coûteraient de l'ordre de 4 × 10² Mo de RAM pour des objets qu'aucun événement ne touche en E1.1. Si une étape rend
   les étoiles modifiables (E2), elles deviennent une catégorie par un nouvel ADR.

## Preuves, par lot
- **P7** (appels directs) : catégorie factice enregistrée dans un test de `content`, ajoutée au magasin,
  `with_property` validé contre ses `PropertySpec`, restauration d'un magasin antérieur.
- **P5** (chemin par événement, ENF-25 « soumise aux événements ») : `modify-body` appliqué à un objet factice par
  le même chemin qu'à un corps réel.
- **P8** (CA-54 complet) : objet factice créé par événement, sauvegardé, rechargé, présent et sélectionnable après
  rejeu ; diff du noyau = 0 ligne.

## Conséquences
- Plus facile : CA-54 (diff limité à un fichier de `content` et une ligne de `builtin()`), panneau EF-10 générique, événement `modify-body` valable pour toute catégorie par clé.
- Plus difficile : erreurs d'unité ou de clé détectées à l'exécution ; tests de `validate` obligatoires par
  catégorie. Les clés usuelles (`mass`, `radius`, `gm`) sont des constantes de `model` pour éviter les fautes.
- Risque : une catégorie future qui exige une primitive de changement nouvelle (ex. terrain) touche
  `events::Change` (noyau) : nouvel ADR à ce moment, pas en E1.1.
