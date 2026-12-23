# ADR-0022 : Événements sur masses-tests sans synchronisation globale (précise ADR-0009 règle 6)

- Statut : Accepté (2026-11-04, décisions owner D53 à D55)
- Décideurs : owner (Hugo), solution-architect ; origine : revue astrophysicist du 2026-10-29 ; à relire : physics-dev,
  astrophysicist, qa-engineer
- Portée : remplace en partie ADR-0009 (règle 6, définitions d'*ancre* et de *point de synchronisation*, message
  `event-apply` de la règle 8). Le reste d'ADR-0009 reste en vigueur. Lié : ADR-0021 (journal, curseur).

## Contexte
ADR-0009 règle 6 impose, pour **tout** événement : pas massif arrêté en `t_e`, toutes les masses-tests coupées en `t_e`,
grille ré-ancrée. Or une masse-test n'a aucune rétroaction (EF-03) : le flux va du massif vers l'anneau, puis vers les
masses-tests, jamais en sens inverse. [masses-tests-pas-decouples.md § 3](../physics/masses-tests-pas-decouples.md) prescrit
déjà « seule cette masse-test, pas de ré-ancrage », et le code le fait (`add_particle`, `set_particle_state`,
`remove_particle`, `NBodyRegion::apply`). La revue du 2026-10-29 relève l'écart : appliquée à la lettre, la règle 6
romprait l'indépendance D5. S'y ajoutent deux écarts de la règle au natif : `H` vaut 32 j (règle 6 : 64 j), et il n'y a
plus de « frame envoyée » : la présentation échantillonne à `t_present` ≤ instant du monde.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| Garder la règle 6 pour tout événement | Un seul chemin | Coupe et ré-ancre 10⁴ trajectoires pour un astéroïde : rompt D5 et l'exigence physique ; ≤ 2 blocs de calcul et horloge bornée pour rien ; contredit le code | masses-tests-pas-decouples.md § 3, § 8.1 |
| **Restreindre la règle 6 aux événements qui touchent le massif ou la région ; classe décidée par le noyau sur les `Change`** | Conforme à la physique et au code ; aucune autre trajectoire touchée ; ENF-09 tenu (un nouveau type n'a rien à déclarer) | Deux chemins à tester ; classification obligatoire | Idem |
| Classe déclarée par chaque `EventType` | Pas d'exécution à blanc | Un type qui se trompe casse EF-03 sans bruit ; méthode de plus dans le trait | ENF-09 |

## Décision
**La règle 6 ne s'applique qu'aux événements de classe `Massif`. Une `MasseTest` n'interrompt que sa cible, sans coupe, sans
ré-ancrage, sans effet sur le massif ni sur les autres masses-tests. La classe est calculée par le noyau sur les primitives
`Change`.**

1. **Classe** d'un événement = la plus forte de ses `Change`, par région touchée :

   | `Change` | Rôle de la cible | Classe | Effet |
   |---|---|---|---|
   | `AddObject`, `RemoveObject`, `SetState` | `TestMass` | `MasseTest` | Propagateur, sans coupe |
   | `SetProperty` | `TestMass` | `MasseTest` | Magasin seul : la propriété sert aux contacts (P6), jamais aux forces. Aucun passage masse-test → massif en E1.1 |
   | `SetProperty` rayon | `Massive` | `Massif` | Synchronisation dure, prédicteurs conservés (§ 3 de la note physique) |
   | `SetProperty` GM, `SetState`, `AddObject`, `RemoveObject` | `Massive` | `Massif` | Synchronisation dure, prédicteurs réinitialisés |
   | `SetFidelity` | Région | `Massif` | Synchronisation dure de la région (P5d) |
   | Aucun changement | — | `Aucune` | Journal et rapport seulement |

   Un impact masse-test–massif reste `Massif` (il modifie le massif). Une autre région n'est jamais touchée (ENF-22).
2. **Conditions de validité** de la classe `MasseTest`, toutes exigées ; l'une manque → `Massif`, ou refus si le changement
   est interdit :
   - région `NBody` ; les régions `Analytic` et `Frozen` n'ont ni blocs ni coupe, leur `apply` s'applique tel quel ;
   - rôle `TestMass` avant et après le changement ; aucun changement de rôle ; un `AddObject` à GM > 0 reste refusé ;
   - aucun changement de `forces`, de `massive_template`, de `StepParams` ;
   - application séquentielle sur le fil de simulation, jamais pendant une propagation, en ordre `EventKey` ;
   - région à l'instant `t_e` exact, état commun ≥ `t_e`, anneau couvrant [`t_e`, état commun] : c'est ce que produit
     `advance_to(t_e)`, qui ne coupe ni pas massif ni bloc.
3. **Séquence** (`World::apply_event`), identique pour les deux classes jusqu'à l'étape 3 :
   1. monde avancé à `t_e` ;
   2. `EventType::apply` à blanc (fonction pure, ADR-0005) avec les états à `t_e` lus dans les polynômes et les sorties
      denses → `Vec<Change>` → classe ;
   3. `snapshot_event_boundary()`, curseur avant E. La prise reste en un point de synchronisation (règle 7) : début du
      bloc contenant `t_e` + événements du bloc ;
   4. `MasseTest` : `Change` appliqués tels quels. `Massif` (P5b) : `hard_sync(t_e, réinitialiser)`, puis second appel
      d'`apply` avec les états exacts ; ce second résultat fait foi ;
   5. magasin, `locals`, `index`, provenance mis à jour ; curseur = clé de E (ADR-0021).
4. **EF-14 sur masse-test.** L'état remplacé est exact en `t_e` : la masse-test repart de `t_e` (b = 0, pas d'essai
   § 2.3). L'état **lu avant** vient de la sortie dense, à `TOL-37` près (1 m ; mesuré 0,12 m), pas d'une coupe. En P5a
   il ne sert qu'à `Original::State` (provenance, hors hachage). Un type futur dont l'effet dépend de cet état (Δv)
   hérite de cet écart ; il devra couper la seule cible s'il exige l'exactitude. **À confirmer par l'astrophysicist.**
5. **Événement immédiat** (hôte, P5d ; remplace « première frame non envoyée ») : en marche, `t_e` = instant courant du
   monde, soit au plus `MAX_LEAD_S` (32 j) après la date affichée ; aucune invalidation. En pause, `t_e` = date présentée,
   par `rebuild` (ADR-0021) : le monde peut être en avance sur l'image figée.
6. **Vocabulaire d'ADR-0009.** *Ancre* T_a : T0, dernier saut, ou dernier événement `Massif` appliqué. *Point de
   synchronisation* : borne de bloc ou instant d'événement `Massif`. La règle 6 d'origine vaut pour la classe `Massif`,
   sauf le point 5 et son chiffrage, refait ci-dessous. La règle 7 est inchangée. `event-apply` (règle 8) disparaît :
   `apply_event` s'exécute dans le fil de simulation, entre deux propagations.
7. **Contraintes pour P6.** Le rattrapage d'une masse-test (`catch_up`) peut produire un contact en `t_c` ≥ `t_e`, dans un
   bloc déjà validé : il doit entrer dans la réduction de la règle 5 avant l'application du contact le plus précoce. Le
   tri des contacts se fait sur les `ObjectId`, jamais sur les indices locaux, décalés par un retrait.

## Effets
**Déterminisme 1/2/3/6 fils.** Inchangé en droit, mieux borné en fait : `catch_up` est séquentiel et rend les mêmes bits
quel que soit le nombre de fragments (fonction pure de l'état à `t_e` et de l'anneau). Le massif ne lit jamais une
masse-test, et `advance_to(t_e)` ne le coupe pas : ses pas sont les mêmes avec ou sans événement. La grille `t_g` ne
bouge pas. Le découpage de l'avance au journal ne change rien : pas naturels, blocs entiers.

**Budget de latence.** CA-45 : ≤ 0,5 s. Même source qu'ADR-0021 (0,85 et 0,31 s par an pour 10⁴ masses-tests, 13 ms par
an pour le massif, **indicatif, à mesurer en CA-45**) :

| Classe | Calcul | 6 fils | 1 fil | Avance jusqu'à l'affichage, à 1 an/s |
|---|---|---|---|---|
| `Massif` | ≤ 2 blocs de 32 j = 0,175 an | ≈ 57 ms | ≈ 151 ms | ≤ 88 ms (32 j) |
| `MasseTest` | 1 particule sur ≤ 1 bloc, à 85 µs par an | ≈ 7 µs | ≈ 7 µs | ≤ 88 ms ; aux vitesses où `MAX_LEAD_S` ne borne pas : ≤ `LEAD_S` = 0,25 s |

Les deux tiennent le budget. Le chiffre `MasseTest` exclut les rencontres proches (sous-pas plus fins, **NON VÉRIFIÉ**).
Après une synchronisation dure, l'anneau est vidé : `publish` à `t_present` < `t_e` n'a plus de source, l'hôte doit alors
amener l'horloge à `t_e` (saut ≤ 32 j, P5b/P5d, à montrer par CA-45). La classe `MasseTest` n'a pas ce saut : l'horloge
n'est jamais bornée.

## Preuves exigées (P5a sauf mention)
| # | Invariant, test |
|---|---|
| 1 | **Massif identique** : deux mondes, l'un avec `AddObject`, `SetState`, `RemoveObject`, `SetProperty` sur masses-tests, en milieu de bloc et en borne : états massifs et compteur de pas bit à bit à ≥ 3 dates, polynômes de l'anneau identiques, `t_g` identique |
| 2 | **Autres masses-tests identiques** : état de chacune bit à bit à ces dates (extension du test D5 de P3 au chemin `World`) |
| 3 | Hachage D7 identique à 1/2/3/6 fils, événements compris |
| 4 | Invariance à la cadence : 1 / 60 / 3 600 tranches, même journal : même hachage, même nombre de sous-pas (CA-15) |
| 5 | Classification : table du point 1, ligne par ligne ; type factice mêlant masse-test et massif → `Massif`, sans ligne modifiée dans le noyau (ENF-09) |
| 6 | Refus et conditions : GM > 0, changement de rôle, massif en P5a → `Skipped` (ADR-0021 règle 6), monde intact |
| 7 | Même `t_e`, même bloc : plusieurs événements `MasseTest` en ordre de `seq` ; restauration puis rejeu : mêmes bits ; P5b : `MasseTest` et `Massif` dans le même bloc, dans les deux ordres |
| 8 | EF-14 : état lu en `t_e` contre coupe exacte sur une copie : ≤ `TOL-37` ; état écrit exact |
| 9 | `publish` et `state_at` à `t` < `t_e` pour un objet ajouté en `t_e` : objet absent, **pas d'erreur** (aujourd'hui `sample_particle` rend une erreur et `publish` échoue en entier) |
| 10 | `NBodyRegion::snapshot` : instant du snapshot = instant du monde, toujours ; son repli au temps validé ferait échouer `check_advance` au retour |
| 11 | CA-45 (P6) : 20 essais à 1 an/s, classes `MasseTest` et `Massif`, médiane ≤ 0,5 s ; compléter par une mesure de `hard_sync` en P5b |

## Ce que voit l'utilisateur
Aucun changement perçu : modifier ou retirer un astéroïde n'interrompt plus rien, sans différence visible en dehors d'une
latence plus faible. Un seul effet de bord à signaler à l'owner (**O4**, conséquence d'EF-03) : changer la masse d'un
astéroïde ou d'une comète, qui sont des masses-tests, ne lui donne aucune gravité ; elle ne sert qu'au bilan d'un impact.
Recommandation : garder ce comportement en E1.1 et l'indiquer dans le formulaire (U3). Variante : promouvoir le corps en
massif au-delà du seuil de `modele-dynamique.md` (10¹⁶ kg), ce qui demande un événement `Massif` et le retrait de la
masse-test, à chiffrer pour P5b.

## Conséquences
- Plus facile : événements sur 10⁴ objets sans coût global ; ADR-0009 aligné sur la physique et le code.
- Plus difficile : `apply` appelé deux fois pour un `Massif` ; `EventType::apply` doit rester strictement pur (ADR-0005) :
  le test 7 et le rejeu d'ADR-0021 le vérifient.
- Risque : un futur `Change` non classé. La classification est un `match` exhaustif, sans bras par défaut : le compilateur
  l'impose. Le cas d'un `SetProperty` futur qui alimente une force est couvert par la table (colonne rôle).

## Amendement (2026-11-23, ADR-0029, D109)

Point 6 (points de synchronisation) complété ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) points 2 et 4) : les sous-systèmes de lunes sont coupés à chaque point de synchronisation (et seulement là ; jamais par l'horloge ni par l'avance du global). L'instant d'une dissolution de sous-système est un point de synchronisation de plus. Ces instants restent des fonctions de l'état et du journal, jamais du nombre de masses-tests (EF-03).

## Amendement (2026-12-23, D163, lot 1c d'E2.1) : avance bornée et temps présenté ralenti
Précise « Effets ». L'avance du monde sur la date présentée est bornée à min(vitesse × 0,25 s, 32 j, 1,5 bloc de masses-tests). Le temps
présenté ne dépasse pas l'instant publié et ralentit au débit tenu par le calcul. Après une synchronisation dure, l'hôte compare la date
présentée du moment, ne la déplace que vers l'avant, et relève l'horloge avant de publier la vue.
