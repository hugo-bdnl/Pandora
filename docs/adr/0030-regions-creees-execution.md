# ADR-0030 : Régions créées à l'exécution, pour un système isolé (E2.1, lot 5 détachable)

- Statut : Accepté (2026-12-23, D157)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, astrophysicist, qa-engineer
- Portée : lot 5 d'E2.1 seulement (D147), reportable en E3.1. Les lots 1 à 4 n'en dépendent pas. Précise ADR-0013
  (règles 1 et 4), ADR-0021 (règles 3 et 7) et ADR-0027 (point 2). Aucun ADR n'est remplacé.

## Contexte
D147 : on crée d'abord dans le système solaire et l'espace proche (jusqu'à 6 685 au), puis dans un système isolé loin
du Soleil. ADR-0013 prévoit des régions indépendantes, mais le code ne sait pas en créer une pendant la partie.

Lu dans le code (`a34de98`) :

| Constat | Où |
|---|---|
| Aucune primitive ne crée de région : `AddObject`, `RemoveObject`, `SetProperty`, `SetState`, `SetFidelity` | `crates/events/src/change.rs:8` |
| Retour arrière refusé si le nombre de régions du snapshot diffère ; l'appariement se fait par rang | `crates/world/src/time_travel.rs:176` |
| Saut de date refusé si le monde n'a pas la seule région 0 | `time_travel.rs:336` |
| Le saut confirmé abandonne déjà journal et objets créés (D57) ; `JumpLoss` ne compte pas les régions | `time_travel.rs`, `jump_loss`, `jump_unchecked` |
| Position saisie bornée à 10¹⁵ m (6 685 au) **de l'origine de la région** | `crates/content/src/bounds.rs:34` |
| Caméra et cibles bornées à 10⁵ au du barycentre solaire | `crates/navigation/src/limits.rs:16`, `is_valid_target`, `clamp_outer` |
| Une partie porte déjà une liste de régions (64 au plus), une section et un `locals` par région ; le chargement les reconstruit toutes par `instantiate` | `crates/scenario/src/save/header.rs`, `save/check.rs`, `crates/world/src/world_save.rs:611` |
| Le scénario n'exporte que les régions de l'ancre et sait reconstruire une seule région solaire | `crates/world/src/world_scenario.rs:43` |
| Le comportement à plusieurs régions est peu testé (échec pendant un retour arrière, image avant `t_e`) | `docs/SUIVIS.md` |

Précision f64, calculée : le pas de représentation vaut 0,125 m à 10¹⁵ m et 4 m à 1 pc. Aucun test ne mesure
l'intégration d'une orbite serrée loin de l'origine : **NON VÉRIFIÉ**. Une région séparée supprime ce problème, puisque
son origine est locale.

## Options considérées
| Option | Pour | Contre |
|---|---|---|
| **A. Un événement crée la région avec son premier corps (`Change::AddRegion`, puis `AddObject`)** | Même chemin que le reste : journal, rejeu, annulation, scénario ; précision locale ; prépare E3.1 | Retour arrière, classement et saut à adapter ; pas de force entre régions |
| B. Régions vides réservées au démarrage | Nombre de régions constant : le retour arrière ne change pas | Origine fixée d'avance ou modifiable après coup ; une région N-corps sans corps est à définir ; parties d'E1.2 (une région) à compléter |
| C. Système isolé dans un monde séparé, choisi au lancement | Aucun changement de `world` pour le retour arrière | Ne se crée pas pendant la partie ; deuxième constructeur de monde ; le Soleil et le système créé ne coexistent pas |
| D. Tout dans la région solaire, borne de position relevée | Forces exactes entre tous les corps | Précision f64 qui se dégrade (4 m à 1 pc) ; les orbites serrées créées réduisent le pas du système solaire |
| E. Reporter en E3.1 | Aucun coût en E2.1 | Pas de système isolé en E2.1 ; prévu par D147 si le lot prend du retard |

Estimation, non mesurée : 5 à 7 fichiers de `world`, `events` et `content` pour A ; B en économise un ou deux.

## Décision
**Option A.** Un événement `create-system` crée une région et son étoile en un seul geste ; E reste le repli.

1. **Primitive.** `Change::AddRegion { region: Region }`. L'événement `create-system` (v1, `pandora-content`) rend
   `AddRegion`, puis un `AddObject` pour l'étoile primaire. Tout ou rien : un échec rétablit l'état d'avant (ADR-0021
   règle 6). Jamais de région vide. La région naît en `NBody`, propagateur neuf à `t_e`. Les corps suivants
   s'ajoutent par l'événement de création normal, qui porte déjà une région.
2. **Identifiant.** `RegionId` attribué à `submit` et porté par la charge utile, comme les `ObjectId` (ADR-0021 règle 7),
   depuis un compteur `next_region_id` du monde, jamais restauré, jamais réutilisé. Au plus 4 régions créées
   `[proposition architecte]`.
3. **Retour arrière et annulation.** Le snapshot fait foi, apparié par `RegionId` et non plus par rang :
   - mêmes régions des deux côtés : chemin actuel, mêmes bits ;
   - région absente du snapshot : retirée ; elle renaît au rejeu, puisque l'événement reste au journal ;
   - région absente du monde vivant : reconstruite par `instantiate`, le chemin du chargement d'une partie.

   Toutes les vérifications précèdent le premier changement, comme aujourd'hui.
4. **Saut de date (D57 inchangée).** La région créée est une modification comme une autre. Le saut avertit, demande
   confirmation, puis repart de Horizons : les régions créées sont perdues. Le refus de `time_travel.rs:336` devient
   « la région 0 existe » et `JumpLoss` compte aussi les régions.
5. **Emplacement et navigation.** Origine entre 5 × 10⁴ et 9 × 10⁴ au du Soleil. La borne de 10⁵ au (EF-09b) **ne change
   pas** et contient toute la région (6 685 au de rayon). Aller plus loin demande une borne par région et relève d'E3.1.
6. **Aucune force entre régions, et c'est affiché** (exigence d'ADR-0013 dès la deuxième région réelle). Mention
   permanente au formulaire et au panneau de tout corps de la région : « Système isolé : l'attraction entre ce système
   et le système solaire n'est pas calculée ». Ordre de grandeur calculé pour 1 M☉ à 5 × 10⁴ au pendant 100 ans : le
   système solaire entier se déplacerait d'environ 12 000 km, avec environ 14 km de déformation à 30 au. L'effet croît
   avec la masse. L'astrophysicist fixe la distance minimale en fonction de la masse.
7. **Pas de passage d'une région à l'autre.** Un corps qui quitte son système reste dans sa région. Le transfert reste
   en E3 (ADR-0013).
8. **Sauvegarde.** Pas de hausse de `SAVE_VERSION` : le format porte déjà plusieurs régions. Seul ajout,
   `next_region_id`, facultatif à la lecture (absent : plus grand identifiant + 1) et écrit seulement si une région a été
   créée. Une partie d'E1.2 reste lisible. L'inverse est faux : E1.2 refuse une partie qui contient ce champ. Le
   scénario ne change pas : la région renaît par rejeu de son événement.
9. **Précision dans l'espace proche.** Le lot 0 mesure la même orbite serrée à l'origine et à 10¹⁵ m. Si l'écart dépasse la
   tolérance de l'astrophysicist, on réduit la distance permise aux créations serrées ; on ne crée pas de région, qui
   supprimerait la force du Soleil.

## Conséquences
- **Plus facile** : systèmes réels et procéduraux d'E3 sur la même primitive ; les orbites du système isolé ne changent
  ni le pas ni un seul bit du système solaire ; une orbite serrée garde la précision locale.
- **Plus difficile** : tout code qui suppose une région (`regions[0]`, « première région » des formulaires) est à revoir ;
  une image demandée avant `t_e` doit omettre la région ; le nom de région saisi ne peut pas être une clé i18n.
- **Risques** : le coût s'ajoute à celui du système solaire, les régions avançant l'une après l'autre (seuils D151 à
  mesurer) ; le budget de rejeu au chargement est partagé entre régions, avec une marge déjà faible à 36 corps
  (ADR-0027, amendement du 2026-12-03).
- **Repli** : si le lot prend du retard, il passe entier en E3.1 et rien n'est livré à moitié. S2.1 n'en dépend pas.

## Vérification
| Preuve | Attendu |
|---|---|
| Système solaire avec et sans système isolé, 1 et 6 fils | Hachage de la région 0 identique |
| Création, retour avant `t_e`, ré-avance ; puis annulation | Hachage égal à l'exécution directe, puis à celle sans l'événement |
| Enregistrer, charger, avancer ; exporter le scénario, rejouer | Hachages égaux ; une partie d'E1.2 se charge |
| Saut de date | Confirmation exigée, région perdue annoncée, système solaire seul ensuite |
| Capture du panneau | Mention d'absence de force visible, FR et EN |
