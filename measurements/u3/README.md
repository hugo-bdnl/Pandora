# Lot U3g : mesures et preuves du lot « événements depuis l'interface »

Date : 2026-11-15. Machine : Ryzen 5 5500, RX 6700, Windows 11, écran 1920 × 1080. Profil `release`, commit de base `e037aa1`
(arbre modifié : fichiers d'U3g et trois correctifs d'interface, voir « Correctifs »). **Machine non au repos** : un agent
relecteur compilait en parallèle pendant certaines mesures ; `PANDORA_MACHINE` n'est pas posée, les résumés
`ui-cost.md` et `ca45-ui.md` sont donc marqués « mesure non officielle ». À refaire sur machine au repos pour valeur officielle.

## Tableau des verdicts

| Mesure | Résultat | Critère | Verdict |
|---|---|---|---|
| Coût de l'interface, `create_aim` (panneau Événements, formulaire de tir visé) | médiane 0,42 ms, p99 0,69 ms | médiane ≤ 1,0 ms, p99 ≤ 1,5 ms | **tenu** |
| Coût, `journal_10k` (10⁴ événements dont 9 000 de Roche, 3 paires) | 0,19 / 0,35 ms | idem | **tenu** |
| Coût, `report_40` (fenêtre de rapport, 40 lignes) | 0,45 / 0,77 ms | idem | **tenu** |
| Coût, `notices_64` (64 notices avec rapports) | 0,76 / 0,98 ms | idem | **tenu** |
| `EventsCache::refreshed`, 10⁴ événements dont 10³ ignorés | médiane 0,097 ms, p99 0,130 ms | ≤ 0,5 ms (indicatif) | **tenu** |
| CA-45 depuis l'interface, masse-test (20 essais, 1 an/s, jeu complet) | médiane 0,328 s (0,153 à 0,470) | ≤ 0,5 s | **tenu** |
| CA-45 depuis l'interface, massif (20 essais) | médiane 0,297 s (0,173 à 0,521) | ≤ 0,5 s | **tenu** |
| `u3g_meteor_on_the_moon_from_the_form_to_the_report` | énergie, TNT, cratère, régime, « estimé, non simulé », lignes « estimation », sans clé nue, en EN et FR | présence | **tenu** |
| EF-19 en moins de 1 s (`ef19_the_out_of_domain_warning_reaches_the_ui_within_one_second`, existant, 5 essais) | pire cas 68,5 ms | < 1 s | **tenu** |
| ENF-01, panneau Événements ouvert (onglet Journal, 1 entrée), `static`, 45 s utiles, 1 s/s | 7 410 images, 164,7 i/s, médiane 6,02 ms, p99 9,15 ms, max 12,7 ms | ≥ 60 i/s, p99 ≤ 25 ms | **tenu** |
| ENF-01 en 1920 × 1080, panneau Événements ouvert (Journal, 1 entrée), machine au repos, `PANDORA_MACHINE` posée | voir `measurements/r3/README.md` (« Reprise en 1920 × 1080 ») : 7 413 images, 166,4 i/s, médiane 6,01 ms, p99 9,20 ms, max 10,9 ms | ≥ 60 i/s, p99 ≤ 25 ms | **tenu** |
| Contrôle à l'écran (6 captures) | voir plus bas | — | 3 défauts corrigés, 5 signalés |

Fichiers : `ui-cost.{md,csv}`, `ca45-ui.{md,csv,log}`, `static/` (`frames.csv`, `run.json`, `phase.log`), `stats.py`
(statistiques de `frames.csv`, `python stats.py static 45`), `drive.ps1` (pilotage d'écran pas à pas), `shots/`.

## Écarts au protocole

- **CA-45** : départ au 1er janvier 1976 (comme `p6f`), car 40 essais à 1 an/s consomment ~80 ans simulés et la plage du
  monde s'arrête en 2076. L'émission se fait à l'image k, l'envoi à l'hôte à l'image k + 1 (§ 6.2). La commande « maintenant »
  d'un formulaire en marche est `[Pause(true), SubmitNow, Pause(false)]` (D76), routée par `dispatch` ; la latence inclut donc
  la pause, le rejeu au passé proche et la reprise. Le corps créé ou retiré est reconnu par le nombre de corps de l'image
  (objets + masses-tests), faute d'identifiant dans `FrameState`. `Ui::frame` n'est pas rejoué dans ce test (son coût est
  mesuré à part, `u3g_cost`).
- **Coût de l'interface** : le cas « journal » vérifie que le journal affiche des lignes ; la fenêtre du rapport est
  ouverte par un rapport d'impact synthétique de 40 lignes (clés et provenances réelles, valeurs de test), `ui` ne
  dépendant pas de `content`. Le rapport réel est rendu par `u3f_report_render.rs` et par le test de la Lune.
- **ENF-01** : les gestes de mise en place (sélection de la Terre, ouverture du panneau, formulaire « Modifier », onglet
  Journal) tombent dans les 25 premières secondes ; les statistiques ne portent que sur les 45 dernières secondes
  (`stats.py static 45`). Sur toute la course (70 s) : 164,6 i/s, p99 9,18 ms, max 17,9 ms. Référence `u2/static` (53 s,
  Terre sélectionnée, sans panneau d'événements) : 164,4 i/s, p99 9,34 ms.
- Points du § 6.3 non rejoués ici : 2 (Soleil × 40, couvert par EF-19 et `u3f_notices`), 4 (« Annuler » du tir), 5 (gestes
  `consumed`, L12 d'U2). À reprendre par l'orchestrateur ou `qa-engineer` si l'owner les exige.

## Correctifs d'interface faits (`crates/ui/src`, petits)

1. `panels/event_form/draw.rs` : le formulaire était ancré en haut à gauche et passait **sous** le panneau Événements (titre et
   premiers champs cachés). Il est maintenant à droite du panneau (`events::PANEL_WIDTH` rendu `pub(crate)`) et au premier plan.
2. `panels/event_form/draw.rs` : le corps défilant du formulaire de tir visé rognait les boutons « Créer » et « Annuler » (coupés
   en deux). Les boutons sont sortis de la zone défilante, dont la hauteur max se calcule sur l'espace restant.
3. `panels/impact_report.rs` : la fenêtre du rapport s'ouvrait en haut à gauche, sous le panneau Événements (titre,
   en-tête et premières lignes cachés). Position initiale à droite du panneau, déplaçable, au premier plan.

`nextest -p pandora-ui -p pandora-app` : 280 tests passent après ces changements (4 mesures `#[ignore]` hors de ce compte).

## Captures (`shots/`, fenêtre 1552 × 903, anglais, défauts du produit)

- `a-events-create.png` : (a) panneau Événements, onglet Créer : « Pick an event type », bouton « Create a body », section
  repliée « Advanced ». Rien de tronqué.
- `b-modify-form.png` : (b) formulaire « Change Earth » : note « Time is paused while you type », masse, rayon, repère, position,
  vitesse (avec la valeur en notation scientifique sous chaque champ), loi de rayon, « When : Now / At date », boutons Apply et
  Cancel. Le temps est en pause (bouton « Resume » dans la barre du temps). Les champs de position sont plus étroits que leurs
  15 chiffres : la fin du nombre est coupée dans le champ (le contenu reste complet).
- `c-refusal.png` : (c) temps relancé pendant la saisie, vitesse modifiée (-29800 m/s), Apply : refus en rouge « Pause time to
  apply a position, a velocity or an aimed shot now. » avec le bouton « Pause time » ; formulaire rempli conservé. Le texte
  rouge sur fond sombre reste lisible.
- `d-journal.png` : (d) onglet Log : « 1. date UTC, Body change », « Earth · User · Applied », boutons « Go to » et « Cancel ».
- `e-impact-report.png` : (e) tir visé sur la Lune (défauts EF-30, 20 j, 20 km/s, 30 j/s) : la fenêtre « Impact report »
  s'ouvre seule, énergie dissipée 2,51 × 10¹⁵ J, équivalent TNT, cratère (transitoire 724 m, final 905 m), lignes « Derived »
  puis « Estimated », notes (régime « cratering », « estimated regime, not simulated », « debris figures are indicative »).
  Le temps s'est mis en pause à l'impact (bouton « Resume », 2026-01-21 11:12 pour un impact au 20 à 23:59).
  `e2-report-closed-banner.png` : même état, rapport refermé (bandeau de notices et journal à 2 entrées, dont « View report »).
- `f-modified-badge.png` : (f) inspecteur de la Terre après masse × 2 : badge orange « Modified » sur la masse
  (1,194 × 10²⁵ kg) et sur le rayon recalculé (8 026,9 km) ; vitesse et distance en « Derived ».
- `g-enf01-end.png` : état à la fin de la course ENF-01 (Journal ouvert, 1 entrée, temps en marche).

## Anomalies vues à l'écran, non corrigées

1. **Glyphe manquant (« □ »)** dans le rapport : « 3,42 × 10□⁸ J/kg » (ligne Specific impact energy) et « 2 × 10□⁵ » (note
   « Projectile-to-target mass ratio below… »). L'exposant négatif `⁻` (U+207B) n'est pas dans la police par défaut d'egui.
   Cause : `format.rs` écrit `10⁻⁵`. À décider : police avec ces glyphes (licence dans `assets/LICENSES.md`) ou notation
   « 10^-5 ». Touche `format.rs`, ses tests et la police : hors d'un petit correctif.
2. **Numéro d'événement incohérent** : le bandeau dit « Event 0 applied » / « Event 1 applied » (identifiant, base 0) alors que le
   journal numérote « 1. », « 2. » (rang, base 1) et que l'en-tête du rapport dit « Event 2, on 2026-01-20 … » pour la même
   création. Origine : l'argument `event` des notices (côté `app`) est l'identifiant brut.
3. **Bandeau de notices coupé par le panneau Événements** : le bandeau (640 pt, centré) passe sous le panneau Événements
   quand la fenêtre fait 1552 px de large : le début des phrases est caché (`e2-report-closed-banner.png`). Les phrases longues
   (avertissements du rapport joints par « ; ») sont aussi rognées par la zone défilante du bandeau, sans points de
   suspension. Aucun placement du bandeau n'évite à la fois le panneau de gauche et l'inspecteur à cette largeur.
4. **Barre du temps qui se réorganise** : selon la largeur du libellé « Pause » ou « Resume » et de la date, les boutons de
   vitesse (« 30 d/s », « 1 wk/s ») passent sur la deuxième ligne ou en sortent d'une image à l'autre (comparer `b-` et `c-`).
5. **Bandeau persistant** : « Event 0 applied. » reste affiché plus d'une minute (il ne s'efface pas seul ; bouton « Dismiss »).
6. Hors U3, vu en passant : les étoiles sont des points blancs de même taille et de même teinte à cette échelle ; sur
   `f-modified-badge.png` la Terre est vue face nuit (date du 31 décembre, 23 h 59).
