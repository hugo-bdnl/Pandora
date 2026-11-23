# ADR-0023 : Contacts et événements de simulation dans le monde natif

- Statut : Accepté (2026-11-11, D63)
- Décideurs : owner (Hugo), solution-architect ; relu par l'astrophysicist (réponses A1 à A5, 2026-11-11)
- Portée : précise ADR-0009 règle 5 (contact le plus précoce et rejet), ADR-0021 règle 8 (événements de simulation),
  ADR-0022 point 6 (vocabulaire : point de synchronisation) et point 7 (contraintes pour P6), ADR-0005 (pureté
  d'`apply`). Plan d'exécution : [plan-p6.md](../architecture/plan-p6.md).

## Contexte
P6 ajoute la détection continue des contacts (EF-24, primaire compris), la fusion (EF-25), le tir visé (EF-23) et
l'avertissement de Roche (EF-29b). Contraintes : l'état reste une fonction pure de (ancre, journal) quelle que soit la
cadence (ENF-08, D5) ; un événement de simulation est une conséquence, retiré au retour arrière et redétecté
(ADR-0021 règle 8) ; à époque égale l'utilisateur passe d'abord ; le contact le plus précoce d'un bloc est résolu par
rejet et re-propagation (ADR-0009 règle 5) ; un impact ne s'annule pas (D54) ; aucune simulation ne s'arrête pour un
événement inapplicable (ADR-0021 règle 6). Le code actuel n'a qu'un squelette : `RegionPropagator::advance_to` rend
`Vec<Contact>` toujours vide, une masse-test sur une surface est une erreur, la production massive ne détecte rien.
Trois écarts entre les ADR et le natif : (1) le monde a un seul instant pour toutes ses régions, une région qui
s'arrêterait seule au contact le désalignerait ; (2) ADR-0009 suppose que la production massive continue à travers un
contact « provisoire », or deux points massifs qui se traversent donnent une singularité au choc frontal ; (3) le `seq`
d'un événement de simulation vient du même compteur que celui de l'utilisateur, qui passerait alors après lui.

## Options considérées
| Sujet | Option | Pour | Contre |
|---|---|---|---|
| Où résoudre | **A. Balayage puis résolution : `occurrences_until(t)` valide sans engager l'instant, le monde choisit la survenue la plus précoce, `resolve_contact(t_c)` la confirme dans sa région, puis les autres régions sont engagées à cet instant** | Toutes les régions au même instant ; cadence sans effet ; règle 5 tenue | Deux méthodes de plus au trait (défauts sans effet) |
| | B. `advance_to` s'arrête au contact dans la région | Une seule méthode | Régions désalignées ; `rewind_to(t)` peut dépasser `t` |
| | C. Impact appliqué à l'instant trouvé sur les polynômes, sans re-coupe | Simple | Contredit la règle 5 (état au contact non exact) |
| Contact massif–massif en avance | **A. Production massive arrêtée au pas du contact ; masses-tests synchronisées à `t_c` (`propagate_exact_to`)** | Aucune singularité ; instant fonction de l'état seul | Nouveau point de synchronisation |
| | B. Production poursuivie à travers le contact | Lettre d'ADR-0009 | NaN ou pas infimes au choc frontal |
| | C. Le monde dépasse l'instant demandé | Pas de synchronisation | `rewind_to(t)` n'atteint plus `t` (EF-08) |
| Ordre des événements de simulation | **A. `seq` dans une bande haute (≥ 2⁶³), compteur propre au monde** | `EventKey` inchangé ; utilisateur d'abord à époque égale | Bande à documenter |
| | B. Clé `(époque, origine, seq)` | Explicite | Change `EventKey`, le journal et l'export |
| Tir visé (EF-23) | **A. Résolu à l'application par `StateLookup::aimed_state` (bac à sable déterministe)** | Charge = intention ; rejeu et export robustes ; noyau générique | Coût du bac à sable à chaque rejeu (≈ 13 ms par an de visée, indicatif, **NON VÉRIFIÉ**) |
| | B. Résolu par l'hôte avant la saisie, état figé dans la charge | Pas de calcul au rejeu | Hôte couplé au format `spawn-body` ; journal dépendant du moment de la saisie |
| Roche (EF-29b) | **A. Sans état : à l'entrée sous `a_fluide`, avertissement sauf contact prévu (approche et périastre osculateur à deux corps ≤ `R_P + R_S`), sinon mention dans le rapport d'impact** | Aucun état par paire ; déterministe ; une alerte par entrée | Prédiction à deux corps (perturbations ignorées sur la branche entrante) |
| | B. État par paire (entrée en attente, décision au périastre ou à la sortie) | Exact | Mémoire 10⁴ × n paires, dans le snapshot |

Sources : ADR-0005, 0009, 0021, 0022 ; [modele-dynamique.md](../physics/modele-dynamique.md) § Détection de collision
continue et § Tir visé ; [impacts.md](../physics/impacts.md) § Limite de Roche ; [validation.md](../physics/validation.md)
§ Collisions et impacts.

## Décision
**Option A sur chaque sujet.**

1. **Survenues.** Une région rend ses survenues (contact candidat, entrée de Roche) d'instant dans [son instant, `t`]
   sans changer son instant. Le monde prend la plus précoce (régions par rang, contacts ordonnés par `ObjectId` :
   `(t_c, corps massif ou plus petit id massif, autre id)`), les contacts avant les entrées de Roche à instant égal.
   À époque égale à celle d'un événement du journal, l'événement passe d'abord, puis le monde rebalaye.
2. **Résolution (règle 5).** `resolve_contact(t_c)` : coupe exacte du massif à `t_c`, masses-tests reprises au début du
   bloc (ou du dernier point de synchronisation) et propagées jusqu'à `t_c` avec détection ; un contact antérieur de
   plus de 10⁻⁶ s fait reprendre la région à l'instant d'avant et recommencer à ce contact ; sinon les paires dont la
   distance exacte à `t_c` est ≤ `(R_i + R_j)(1 + 10⁻⁹) + 1 m` sont confirmées (1 m = 8 ulp à `|r|` = 10¹⁵ m, `TOL-54`),
   les autres « disparaissent » et la région repart de la coupe. Huit itérations au plus. La bissection s'arrête aussi
   quand l'intervalle ne se coupe plus (`t_mid == t_lo` ou `t_mid == t_hi`). Source :
   [modele-dynamique.md § Confirmation d'un contact après la coupe](../physics/modele-dynamique.md).
3. **Points de synchronisation** (complète ADR-0022 point 6) : borne de bloc, instant d'événement `Massif`, instant de
   contact résolu, instant d'un contact massif–massif détecté en avance. Tous sont des fonctions de l'état et du journal.
4. **Événements de simulation.** Enveloppe d'origine `Simulation`, `EventId` du compteur du monde, `seq` =
   `SIMULATION_SEQ_BASE` (2⁶³) + compteur propre, monotone, jamais restauré. `rewind_to` et `rebuild` retirent du journal
   ceux de clé > curseur restauré ; `with_event_log` les refuse. Un impact dont l'application échoue deux fois sur la
   même paire au même instant est une erreur fatale de l'hôte (corps interpénétrés, aucune suite physique) ; les cas
   physiques limites (masse inconnue, bornes du résultat) sont traités par le type d'événement, qui retombe sur une
   absorption sans transfert.
5. **Visée.** `StateLookup` gagne `aimed_state(&AimQuery)` (défaut : refus) ; le monde l'implémente par un bac à sable
   massif de `t_e` à `t_i`, puis la masse-test propagée en arrière sur ses polynômes (`propagate_back_to`), puis
   vérifiée en marche avant dans le même bac à sable (échec : `AimFailed`, l'événement est ignoré avec son motif).
   Fonction pure de l'état à `t_e` et de la requête. Domaine : modele-dynamique.md § Domaine du tir visé.
6. **Roche** : règle A (impacts.md § Règle sans état, R-1 à R-4) ; un objet créé, déplacé, ou dont le GM ou le rayon
   change, s'il se trouve dans la zone, compte comme une entrée.

## Conséquences
- Plus facile : un seul chemin d'impact (événement `impact` journalisé, classe calculée sur les `Change`) ; levée du
  refus O-2 (recouvrement → impact à `t_e`) ; démo EF-30 exprimée comme une intention rejouable.
- Plus difficile : `NBodyRegion` porte la détection, l'arrêt de production et la résolution ; trois fichiers déjà au-delà
  de 800 lignes (`propagator.rs`, `nbody.rs`, `world.rs`) sont découpés d'abord, sans changement de comportement.
- Risques : chaque impact coupe toutes les masses-tests (écart `TOL-50`, ≤ 2 blocs de calcul ≈ 57 ms à 6 fils,
  indicatif, suivi « coût des impacts ») ; la prédiction de Roche à deux corps peut mal classer une paire rasante (accepté
  en R1, impacts.md) ; un tir visé en dehors du domaine de `TOL-24` reste valide mais sans garantie de délai ; un
  événement de simulation change d'`EventId` après un retour arrière (le hachage D7 n'en dépend pas, les tests comparent
  époque, type, charge et rapport).

## Amendement (2026-11-23, ADR-0029, D109)

Complété par [ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) points 2 et 4 :
- **Point 1** : nouvelle survenue `HierarchyBreak { system, motif }` (lune non liée, sortie d'une fraction du rayon de Hill, intrusion d'un corps massif, planète retirée ; seuils : astrophysicist), rendue par la région avec les autres survenues et ordonnée de la même façon. Les contacts internes à un sous-système (forme aplatie, D104) suivent le point 2, avec coupe du global.
- **Point 3** : « dissolution d'un sous-système » est un point de synchronisation ; les sous-systèmes sont coupés à chaque point de synchronisation.
- **Point 4** : une `HierarchyBreak` produit l'événement de simulation `dissolve-subsystem` (même enveloppe, même bande `seq`) ; son rapport porte le motif et alimente la notification EF-45 (D107).
