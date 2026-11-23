# ADR-0015 : Politique de snapshots du moteur natif — cache borné à 512 Mio au-dessus d'ancre + journal

- Statut : Accepté (2026-10-21, décision owner D41 ; révision 2 après revue adverse : m5, m6)
- Décideurs : owner (Hugo), solution-architect ; à relire : physics-dev, astrophysicist

## Contexte
EF-08 : retour à un snapshot S → état bit-identique à S ; politique (fréquence, plafond) à redéfinir pour le
natif dans le budget ENF-04 (RAM du processus ≤ 4 Go, scène de référence, 60 s). EF-15 : annulation par snapshot.
ADR-0005 : rejeu « état initial + journal ». Politique web précédente ([budget-performance.md § 4.1](../architecture/budget-performance.md)) :
ancre + 10 événement + 40 récent + 30 historique, ≈ 1,2 Mo chacun, ≤ 100 Mo. Ce chiffre de 1,2 Mo est faux pour le
schéma retenu : l'état de reprise d'une masse-test à pas découplé est ≈ 52 f64 (x, v, résidus, b, e, dt, indicateurs),
soit ≈ 4,2 Mo pour 10⁴ ([masses-tests-pas-decouples.md](../physics/masses-tests-pas-decouples.md) § Snapshots) ; les
paramètres de pas en vigueur doivent aussi y figurer ([modele-dynamique.md](../physics/modele-dynamique.md) § Snapshots
et reprise, réserve levée le 2026-10-20). Prototype rs : RAM 751 Mo
(Q4). D30b : la réactivité (durée du retour arrière) est une qualité.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Même structure de classes, recalibrée : ≈ 4,3 Mo / place, 81 places ≈ 350 Mo, plafond dur 512 Mio** | Garde la réactivité promise (≤ 1 s de ré-intégration sur les ~40 dernières s de calcul) ; plafond 536,9 Mo = 13,4 % d'ENF-04 (4 Go = 4 × 10⁹ o) ; pic RAM estimé ≤ 1,7 Go (ci-dessous) | Plus de RAM que le web | budget-performance.md § 4.1 ; Q4 (RAM rs) |
| B. Plafond conservé à 100 Mo (≈ 23 places) | Mémoire faible | Retour arrière plus lent au-delà de quelques secondes (dégradation de réactivité, refusée par D30b alors que la mémoire est disponible) | D30b |
| C. Snapshots compressés (zstd sans perte) | ÷ 2 à 4 en mémoire **NON VÉRIFIÉ** (f64 peu compressibles) | Coût CPU à chaque prise et restauration, dépendance de plus ; sans besoin dans le budget | — |

## Décision
**Option A.**

Pic RAM estimé (majorant, **NON VÉRIFIÉ** avant mesure P4 / Q3) : prototype rs 751 Mo (Q4, avec galaxie factice)
+ plafond des snapshots 537 Mo + texture de la Terre gardée en RAM après envoi (≤ 311 Mo en BC7 avec mips, D39 ; 0 si
la copie est libérée après envoi au GPU) + catalogue d'étoiles (≈ 5 × 10⁵ étoiles : 482 106 Gaia G ≤ 10 + ≈ 1,7 × 10⁴
Hipparcos, A1 ; ≈ 136 o par `StarRecord` → ≈ 68 Mo) ≈ 1,67 Go, sous 4 × 10⁹ o.

1. **Contenu** (prise seulement en un point de synchronisation validé t_S, ADR-0009 règle 7) : par région, snapshot
   du propagateur — massif : **état de reprise au début du pas qui contient t_S** (le pas massif n'est jamais coupé
   par un snapshot), soit `t` et résidu, x, v et résidus, `dt`, `b`, `e`, compteurs, indicateur premier pas ; masses-tests :
   état commun à t_S, état de reprise complet ; **paramètres de pas en vigueur** (`StepParams`, champs obligatoires) :
   `dt_max` massif, `dt_max` des masses-tests, ε, facteur de sécurité, seuil et nombre max d'itérations du
   correcteur, `ℓ_max`, η du limiteur, origine de grille `t_g` (modele-dynamique.md § Snapshots et reprise) ; magasin d'objets (`Arc`, partagé tant qu'aucun événement
   ne l'a changé, ADR-0011) ; journal et file d'événements ; compteurs d'identifiants. L'anneau de polynômes n'est
   pas sauvegardé (reconstruit). Test : restaurer S puis avancer N pas = avancer N pas sans restauration, hachage
   D7 égal.
2. **Classes** : ancre (T0 ou dernier saut de date, jamais évincée) ; événement (avant chaque événement appliqué,
   10 derniers) ; récent (premier point de synchronisation après chaque **1 s de temps de calcul d'intégration**
   cumulé, 40) ; historique (promotion d'un récent tous les 10 s de calcul, 30, éclaircissement un sur deux de la
   moitié ancienne). Choisir l'instant de prise selon le temps de calcul ne change pas l'état (déterminisme
   intact).
3. **Plafond dur** `SnapshotPolicy::hard_cap_bytes` = 512 Mio : au-delà (scène plus grosse, ENF-26), réduire
   d'abord historique, puis récent ; l'ancre et les 10 événements restent. Les snapshots sont un cache : en évincer
   ralentit le retour arrière, ne le casse jamais (repli : snapshot antérieur + journal).
4. **Mesure** : `SnapshotStats` (octets, nombre par classe, durée de la dernière ré-intégration) écrit dans
   `run.json` ; CA-30 vérifie la taille réelle et le plafond, CA-82 le pic RAM total.

## Conséquences
- Plus facile : réactivité inchangée par rapport à la conception web, avec la vraie taille de l'état.
- Plus difficile : ≈ 350 Mo résidents en usage prolongé ; à suivre en Q3 avec les textures (Terre ≥ 21 600 px).
- Risque : si le pic RAM de CA-82 dépasse 4 Go, réduire `history_slots` d'abord (paramètre, pas de code).
  Chiffres à réviser après mesure en P4 (taille réelle d'un snapshot consignée).

## Amendement (2026-11-23, ADR-0029, D109)

§ 1 (contenu) complété ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) point 4) : le snapshot d'une région N-corps porte aussi la liste des sous-systèmes non dissous et, pour chacun, son état exact au début du bloc courant (point de synchronisation, même instant de reprise que les masses-tests) avec l'état IAS15 complet. L'anneau d'un sous-système n'est pas sauvegardé (reconstruit). Le plafond de 512 Mio est inchangé ; la taille d'une place est remesurée au banc B0 (B0-7).
