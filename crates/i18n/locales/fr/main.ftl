# Textes français de l'interface (lot U2a). Les nombres réels sont formatés par `ui::format`, pas par Fluent.

# Langue et erreurs
ui-lang-label = Langue
ui-lang-en = EN
ui-lang-fr = FR
ui-lang-hint = Changer la langue de l'interface
ui-i18n-parse = Les traductions de la langue { $lang } n'ont pas pu être chargées : { $message }

# Panneau du corps
ui-inspector-title = Corps sélectionné
ui-inspector-empty = Cliquez sur un corps dans la scène, ou cherchez-le par son nom.
ui-inspector-close = Fermer
ui-row-name = Nom
ui-row-category = Catégorie
ui-row-region = Région
ui-row-fidelity = Fidélité
ui-row-mass = Masse
ui-row-radius = Rayon
ui-row-speed = Vitesse héliocentrique
ui-row-distance-sun = Distance au Soleil
ui-region-solar-system = Système solaire
ui-value-unavailable = —
ui-state-approximate = État approché : la dernière image publiée, pas la date affichée exacte.

# Badges de provenance (EF-44)
ui-badge-real = Réel
ui-badge-derived = Dérivé
ui-badge-generated = Généré
ui-badge-created = Créé
ui-badge-modified = Modifié
ui-badge-estimated = Estimé
ui-badge-speculative = Spéculatif
ui-detail-real = Source : { $citation } ({ $url }), extraite le { $date }, licence { $license }.
ui-detail-derived = Dérivé avec { $model } à partir de { $inputs }.
ui-detail-derived-state = Dérivé de Horizons (époque { $epoch }) par propagation de Pandora jusqu'à l'ancre { $anchor }.
ui-detail-state-model = Calculé par { $model } depuis l'état à l'ancre ({ $anchor }).
ui-detail-input-quantity = { $name } ({ $quantity })
ui-detail-generated = Générateur { $generator } version { $version }, graine { $seed }.
ui-detail-created = Créé par l'événement { $event }.
ui-detail-modified = Modifié par l'événement { $event }.
ui-detail-modified-rule = Loi : { $rule }.
ui-detail-modified-original = Valeur d'origine : { $value } ({ $origin }).
ui-detail-estimated = Estimé avec { $model }.
ui-detail-speculative = Hors domaine de validité de { $model } : { $reason }.
ui-detail-mass-from-gm = Convertie depuis GM avec G = { $g } m³ kg⁻¹ s⁻².
ui-detail-mass-original-effective = La valeur d'origine comprend les lunes { $moons }, non simulées à part ; planète seule : { $mass }.
ui-detail-mass-effective = La dynamique emploie la masse effective { $mass } : la planète plus les lunes { $moons }, repliées en elle et non simulées à part.
ui-detail-input-value = { $name } : { $value }
ui-input-planet-alone = planète seule
provenance-reason-star-mass-out-of-range = la masse est hors de 0,179 à 31 masses solaires : la relation est extrapolée
provenance-reason-off-model = valeur fixée par vous, hors modèle
provenance-reason-planet-radius-extrapolated = hors du domaine publié de la relation : rayon extrapolé

# Fidélités, catégories et modèles
ui-fidelity-nbody = N-corps
ui-fidelity-analytic = Analytique
ui-fidelity-frozen = Figé
category-star = Étoile
category-planet = Planète
category-moon = Lune
category-dwarf-planet = Planète naine
category-asteroid = Astéroïde
category-test-mass = Masse-test
category-debris-cluster = Amas de débris
category-meteor = Météore
category-small-body = Petit corps
ui-model-kepler-conic = Conique képlérienne (analytique)
ui-model-frozen-state = État figé
ui-model-ias15-nbody = Intégration N-corps IAS15
ui-model-planet-effective-gm = Masse effective de la planète (planète et lunes repliées)
ui-model-radius-constant-density = Rayon à densité constante
ui-model-stellar-eker-2018 = Relation masse-rayon stellaire (Eker et al. 2018)

# Unités
ui-unit-kg = kg
ui-unit-km = km
ui-unit-km-s = km/s
ui-unit-au = au
ui-unit-utc = UTC

# Temps (EF-05 à EF-08)
ui-time-title = Temps
ui-time-pause = Pause
ui-time-resume = Reprendre
ui-time-speed = Vitesse
ui-time-speed-hint = Temps simulé par seconde réelle
ui-time-date-label = Aller à la date (UTC)
ui-time-date-hint = AAAA-MM-JJ hh:mm:ss
ui-time-go = Aller
ui-time-go-hint = Repart du vrai ciel, entre 1976 et 2076. Vos modifications sont perdues, sauf retour à une date déjà jouée.
ui-time-rewind-hour = −1 h
ui-time-rewind-day = −1 j
ui-time-rewind-month = −30 j
ui-time-rewind-hint = Revenir dans l'historique enregistré ; vos événements sont conservés.
ui-time-shown = { $date } UTC
ui-time-clamped = Simulation en retard
ui-time-clamped-hint = L'instant affiché est borné : la simulation ne suit pas la vitesse demandée.
ui-time-sim-limit = Limite de la simulation : 16 mars 12 077.
ui-time-range-end-hint = La simulation est en pause à la dernière date disponible. Revenez en arrière, ou repartez du vrai ciel entre 1976 et 2076.
ui-time-confirm-jump = Confirmer le saut
ui-time-confirm-jump-hint = Le saut repart des éphémérides et efface vos modifications.
ui-warp-s = { $value } s/s
ui-warp-min = { $value } min/s
ui-warp-hour = { $value } h/s
ui-warp-day = { $value } j/s
ui-warp-week = { $value } sem/s
ui-warp-year = { $value } an/s
ui-progress-replay = Recalcul en cours… { $percent } %
ui-date-format = Format de date invalide. Attendu : AAAA-MM-JJ hh:mm:ss (UTC).
ui-date-advance = Date après 2076 : « Aller à la date » ne va pas si loin. Avancer jusqu'à cette date ?
ui-date-extended = Calendrier prolongé, heure UTC estimée
ui-advance-button = Avancer…
ui-advance-hint = Calcule la suite de votre partie, jusqu'en l'an 12 077. Vos astres et vos événements sont gardés.
ui-advance-title = Avancer
ui-advance-submit = Avancer
ui-advance-span = Durée
ui-advance-span-100 = + 100 ans
ui-advance-span-1000 = + 1 000 ans
ui-advance-span-10000 = + 10 000 ans
ui-advance-date = Date d'arrivée (UTC)
ui-advance-wait = Attente estimée : environ { $duration }. Un passage très proche entre deux astres peut l'allonger.
ui-advance-wait-pending = Estimation de l'attente…
ui-advance-wait-unknown = Attente non estimée.
ui-advance-follow-moons = Suivre aussi les lunes des autres planètes : attente d'environ { $duration }
ui-advance-follow-moons-unknown = Suivre aussi les lunes des autres planètes : attente non estimée
ui-advance-group-computed = Soleil, planètes, Pluton, Lune, Cérès, Pallas, Vesta
ui-advance-group-created = Corps créés ou modifiés, météores, systèmes isolés
ui-advance-group-moons = Lunes des autres planètes
ui-advance-group-asteroids = Astéroïdes du catalogue
ui-advance-tracked = suivi
ui-advance-kept = orbite gardée, place non calculée
ui-advance-unmeasured = suivi, précision non mesurée après 100 ans
ui-advance-not-tracked = non suivi : orbite de départ gardée, place non prédite
ui-advance-moon-unpredicted = Lune : position non prédite
ui-advance-running = Avance en cours : { $date }. Encore { $duration } environ.
ui-advance-running-unmeasured = Avance en cours : { $date }.
ui-advance-stop = Arrêter ici
ui-advance-return = Revenir au départ de l'avance
ui-advance-shorter = Refaire une avance plus courte
ui-duration-s = { $value } s
ui-duration-min = { $value } min
ui-duration-h = { $value } h
ui-precision-error = Erreur du modèle : moins de { $km } km sur la position
ui-precision-modified = Erreur du modèle, pas un écart au vrai ciel : votre système est modifié. Une rencontre proche la rend caduque.
ui-precision-estimated = Position : estimée
ui-precision-unpredicted = Position : non prédite
ui-precision-unverified = Position : non vérifiée
ui-precision-face-estimated = Heure et face de la Terre : estimées
ui-precision-face-unpredicted = Heure et face de la Terre : non prédites
ui-precision-earth-axis = Axe et saisons de la Terre : estimés
ui-precision-other-axis = Axe et heure : approchés
ui-date-out-of-range = La date { $date } est hors de la plage prise en charge ({ $min } à { $max }, UTC).

# Notices
ui-notice-title = Notifications
ui-notice-dismiss = Fermer
ui-notice-info = Information
ui-notice-warning = Avertissement
ui-notice-error = Erreur
ui-notice-event-applied = Événement { $event } appliqué.

# Vue
ui-view-title = Vue
ui-view-camera = Caméra
ui-view-camera-orbit = Orbite
ui-view-camera-follow = Suivi
ui-view-camera-free = Libre
ui-view-scale = Échelle
ui-view-scale-real = Réelle
ui-view-scale-enlarged = Agrandie
ui-view-exposure = Exposition

# Recherche
ui-search-label = Rechercher
ui-search-hint = Nom d'un corps…
ui-search-no-result = Aucun corps correspondant.
ui-marker-group = { $name } +{ $count }
ui-marker-group-hint = { $count } corps proches à l'écran : cliquer pour les lister
ui-row-map = Carte
ui-map-mapped = { $percent } % cartographié
ui-detail-map-coverage = Source : { $source }. Part de la surface couverte par la carte, pondérée par l'aire, lue dans le masque de couverture de la texture ; le reste est dessiné en teinte neutre (non cartographié).
ui-unmapped-label = non cartographié

# Crédits (EF-34)
ui-credits-button = Crédits
ui-credits-title = Crédits et licences
ui-credits-missing = Le fichier des crédits est absent ou vide.
ui-credits-close = Fermer

# Modèles de calcul des rapports d'événement (U3b)
ui-model-impact-geometry = Géométrie de l'impact (positions et vitesses relatives)
ui-model-impact-energy-reduced-mass = Énergie cinétique à masse réduite
ui-model-collins-2005-crater = Loi de cratère de Collins et al. (2005)
ui-model-leinhardt-stewart-2012-regime = Régime de collision de Leinhardt et Stewart (2012)
ui-model-roche-fluid-murray-dermott-1999 = Limite de Roche fluide (Murray et Dermott 1999)
ui-model-impact-perfect-merge = Fusion parfaite des deux corps
ui-model-tidal-entry-geometry = Géométrie à l'entrée sous la limite de Roche
ui-model-disruption-mp20 = Part liée et part échappée à la rupture (modèle publié ; deux amas : construction de Pandora)

# Types d'événement (U3b), un libellé par `EventKind` de `content`
ui-event-kind-modify-body = Modification d'un corps
ui-event-kind-spawn-body = Création
ui-event-kind-create-body = Création
ui-event-kind-create-system = Création d'un système isolé
ui-journal-creation-star = Création : étoile
ui-journal-creation-planet = Création : planète
ui-journal-creation-asteroid = Création : astéroïde
ui-journal-creation-meteor = Création : météore
ui-event-kind-remove-body = Suppression d'un corps
ui-event-kind-set-fidelity = Changement de fidélité
ui-event-kind-impact = Impact
ui-event-kind-tidal-warning = Limite de marée (avertissement)
ui-event-kind-long-advance = Avance de plus de 100 ans
ui-event-kind-disruption = Rupture d'un astre

# Événements : bouton, panneau, date, origine et statut (U3a, U3e)
ui-events-button = Événements
ui-events-button-hint = Créer, modifier ou supprimer un corps, et consulter le journal
ui-events-title = Événements
ui-events-tab-create = Créer
ui-events-tab-journal = Journal
ui-events-close = Fermer
ui-events-create-pick = Que voulez-vous créer ?
ui-event-date-past = La date de l'événement précède la date affichée : un événement ne peut pas changer le passé.
ui-event-origin-user = Utilisateur
ui-event-origin-simulation = Simulation
ui-event-status-scheduled = Planifié
ui-event-status-applied = Appliqué
ui-event-status-skipped = Ignoré

# Journal des événements (U3e)
ui-journal-title = Journal des événements
ui-journal-empty = Aucun événement pour l'instant.
ui-journal-col-number = N°
ui-journal-col-date = Date (UTC)
ui-journal-col-kind = Type
ui-journal-col-object = Objet
ui-journal-col-origin = Origine
ui-journal-col-status = Statut
ui-journal-cancel = Annuler
ui-journal-cancel-hint = Annule cet événement : la simulation est recalculée sans lui.
ui-journal-cancel-cause-hint = Conséquence de la simulation : annulez l'événement qui l'a causée.
ui-journal-report = Voir le rapport
ui-journal-goto = Aller à
ui-journal-skip-reason = Ignoré : { $reason }
ui-journal-raw-reason = Détail : { $reason }
ui-journal-object-pair = { $first } et { $second }
ui-journal-tidal-group = { $body } : sous la limite de marée d'un corps fluide ({ $primary }). Cohésion inconnue, rupture non calculée (entrées : { $count }, dernière le { $date } UTC)
ui-journal-tidal-star-group = { $body } : sous la limite de marée ({ $primary }). Perte de matière d'une étoile non calculée (entrées : { $count }, dernière le { $date } UTC)
ui-journal-group-expand = Afficher les entrées
ui-journal-group-collapse = Masquer les entrées

# Rapport d'événement (U3f)
ui-report-close = Fermer
ui-report-event = Événement { $event }, le { $date } UTC
ui-report-col-quantity = Grandeur
ui-report-col-value = Valeur
ui-report-col-source = Source
ui-report-warnings = Mentions
ui-report-no-items = Aucune grandeur dans ce rapport.
ui-report-sources = Détail des sources

# Notices d'événement (U3f)
ui-notice-view-report = Voir le rapport
ui-notice-goto = Aller à l'astre
ui-notice-catalog-absorbed = Astéroïdes absorbés : { $body } (nombre : { $count }, dernier le { $date } UTC)
ui-notice-event-warnings = Événement { $event } : { $warnings }
ui-notice-tidal-group = { $body } : sous la limite de marée d'un corps fluide ({ $primary }). Cohésion inconnue, rupture non calculée (entrées : { $count }, dernière le { $date } UTC)
ui-notice-tidal-star-group = { $body } : sous la limite de marée ({ $primary }). Perte de matière d'une étoile non calculée (entrées : { $count }, dernière le { $date } UTC)

# Panneau du corps : grandeurs et boutons d'événement (U3f)
ui-row-luminosity = Luminosité
ui-row-temperature = Température effective
ui-inspector-modify = Modifier…
ui-inspector-remove = Supprimer…
ui-inspector-aim = Viser ce corps…

# Formulaires d'événement : titres, actions, moment (U3c)
ui-form-title-modify = Modifier { $name }
ui-form-title-spawn-asteroid = Créer un astéroïde
ui-form-title-spawn-meteor = Créer un météore
ui-form-title-new-asteroid = Nouvel astéroïde
ui-form-title-new-meteor = Nouveau météore
ui-form-title-launch = Lancer un corps (cible : { $name })
ui-form-title-remove = Supprimer { $name }
ui-form-title-fidelity = Fidélité de la région
ui-form-apply = Appliquer
ui-form-create = Créer
ui-form-launch = Lancer
ui-form-remove = Supprimer
ui-form-cancel = Annuler
ui-form-when = Quand
ui-form-when-now = Maintenant
ui-form-when-date = À la date
ui-form-date-label = Date (UTC)
ui-form-paused-note = Le temps est en pause pendant la saisie.
ui-form-pause-at-impact = Mettre en pause à l'impact

# Formulaires d'événement : champs (U3c)
ui-form-mass = Masse
ui-form-radius = Rayon
ui-form-position = Position
ui-form-velocity = Vitesse
ui-form-name = Nom
ui-form-kind = Type
ui-form-frame = Mesuré depuis
ui-form-frame-primary = l'astre central
ui-form-frame-barycentric = le centre de gravité du système
ui-form-radius-law = Loi de rayon
ui-form-radius-law-hint = Rayon du corps après un changement de masse
ui-form-radius-law-default = Par défaut
ui-form-radius-law-constant-density = Densité constante
ui-form-radius-law-constant-radius = Rayon constant
ui-form-radius-law-stellar = Relation stellaire
ui-form-spawn-kind-meteor = Météore
ui-form-spawn-kind-asteroid = Astéroïde
ui-form-spawn-kind-planet = Planète
ui-form-spawn-kind-star = Étoile
ui-form-trajectory = Trajectoire
ui-form-trajectory-free = Libre
ui-form-trajectory-relative = Relative à un corps
ui-form-trajectory-aimed = Visée sur un corps
ui-form-trajectory-free-hint = Position et vitesse mesurées depuis le centre de gravité du système.
ui-form-reference = Corps de référence
ui-form-aim-target = Cible
ui-form-aim-impact-days = Impact après le départ (jours)
ui-form-aim-speed = Vitesse d'impact
ui-form-aim-direction = Direction d'arrivée
ui-form-aim-impact-parameter = Angle d'impact
ui-form-aim-angle = 0° : de face. Plus l'angle est grand, plus le choc est rasant.
ui-form-aim-azimuth = Côté touché
ui-form-readback = = { $value }
ui-form-readback-solar-mass = = { $value } masses solaires
ui-form-fidelity-region = Région
ui-form-fidelity-level = Niveau
ui-form-fidelity-advanced = Avancé
ui-form-fidelity-hint = Analytique : chaque corps suit une conique de Kepler autour du corps central, sans interaction entre corps ni détection d'impact ; une orbite non liée est refusée. Figé : les corps s'arrêtent à leur position au moment du changement et le temps n'agit plus sur eux ; leur vitesse est gardée pour repartir sans saut. L'événement s'annule comme les autres.

# Formulaires d'événement : indications et refus (U3c)
ui-form-hint-test-mass = Trop petit pour attirer les autres astres : sa masse ne compte que pour l'impact.
ui-form-hint-massive = Corps massif : il exerce sa gravité sur les autres corps.
ui-form-star-out-of-domain = Hors du domaine de { $min } à { $max } masses solaires : valeurs extrapolées.
ui-form-nothing-changed = Aucun champ n'a changé.
ui-form-state-now-only = La position et la vitesse ne se modifient que maintenant : un événement daté remplacerait tout l'état.
ui-form-pause-for-state = Mettez le temps en pause pour appliquer une position, une vitesse ou un tir visé maintenant.
ui-form-pause-button = Mettre en pause
ui-form-error-number = Valeur numérique attendue.
ui-form-error-mass-positive = La masse doit être strictement positive.
ui-form-error-radius-positive = Le rayon doit être strictement positif.
ui-form-error-mass-max = La masse dépasse la borne physique ({ $max } kg).
ui-form-error-radius-max = Le rayon dépasse la borne physique ({ $max } m).
ui-form-error-radius-max-km = Le rayon dépasse la borne physique ({ $max } km).
ui-form-error-position-max = La position dépasse la borne physique ({ $max } m).
ui-form-error-speed-max = La vitesse dépasse la borne physique ({ $max } m/s).
ui-form-error-speed-positive = La vitesse doit être strictement positive.
ui-form-error-mass-min-massive = Un corps massif doit peser au moins { $min } kg.
ui-form-error-name-empty = Le nom ne peut pas être vide.
ui-form-error-name-too-long = Le nom dépasse { $max } caractères.
ui-form-error-impact-parameter = L'angle d'impact doit être compris entre { $min }° et { $max }°.
ui-form-error-impact-window = L'impact doit tomber après le départ, au plus { $span } jours plus tard.
ui-form-error-direction-zero = La direction d'arrivée ne peut pas être nulle.
ui-form-error-no-target = Aucun corps n'est sélectionné.

# Fichiers : menu, boîtes, confirmations (U4b)
ui-file-menu = Fichier
ui-file-save-game = Enregistrer la partie…
ui-file-load-game = Charger une partie…
ui-file-export-scenario = Exporter le scénario…
ui-file-import-scenario = Importer un scénario…
ui-file-demo = Démonstration
ui-file-save-game-title = Enregistrer la partie
ui-file-load-game-title = Charger une partie
ui-file-export-scenario-title = Exporter le scénario
ui-file-import-scenario-title = Importer un scénario
ui-file-filter-game = Partie Pandora (*.pandora-save)
ui-file-filter-scenario = Scénario Pandora (*.pandora.json)
ui-file-confirm-discard = Vos événements ont changé depuis le dernier enregistrement. Continuer et perdre ces changements ?
ui-file-confirm-continue = Continuer
ui-file-confirm-cancel = Annuler
ui-file-overwrite = Le fichier { $file } existe déjà. Le remplacer ?
ui-file-path-protected = Un fichier ne peut pas être enregistré dans le dossier { $folder } de l'application. Choisissez un autre dossier.
ui-file-busy = Opération sur un fichier en cours…
ui-file-demo-missing = La partie de démonstration est introuvable : elle est livrée avec l'application.

# Notices de fichier (U4b)
ui-notice-scenario-imported = Scénario { $file } importé.
ui-notice-scenario-exported = Scénario enregistré sous { $file }.
ui-notice-game-saved = Partie enregistrée sous { $file }.
ui-notice-game-loaded = Partie { $file } chargée.
ui-notice-detail = { $detail }

# Démonstration (U4b)
ui-demo-label = Démonstration
ui-demo-loading = Chargement de la démonstration…
ui-demo-flying = Vol vers la Lune
ui-demo-firing = Un météore est lancé sur la Lune
ui-demo-cruise = Le météore file vers la Lune
ui-demo-approach = Approche finale, temps ralenti
ui-demo-report = Rapport d'impact
ui-demo-done = Fin de la démonstration

# Historique d'une partie chargée (U4b)
ui-event-historical = Historique
ui-event-historical-hint = Cet événement précède la partie chargée : il reste visible mais ne peut plus être annulé.

# Valeurs de l'argument « what » des refus de fichier (U4b)
ui-what-events = événements
ui-what-data-digests = empreintes des fichiers de données
ui-what-generators = générateurs
ui-what-regions = régions
ui-what-text = longueur de texte
ui-what-event-id = identifiant d'événement
ui-what-event-seq = numéro de séquence d'événement
ui-what-object-id = identifiant d'objet
ui-what-solar-1pn = réglage de la correction relativiste
ui-what-test-mass-set = jeu de masses-test
ui-what-locals = objets locaux
ui-what-counters = compteurs
ui-what-length = longueur de section
ui-what-digest = somme de contrôle de section
ui-what-codec = format de section

# Lunes : notifications regroupées et journal de la dissolution d'un système (lot 3b d'E1.2, EF-45)
ui-notice-moon-unbound = Lune non liée : { $moon } n'est plus retenue par { $planet } (nombre : { $count }, dernière le { $date } UTC)
ui-notice-moon-collision = Collision d'une lune : { $moon } (nombre : { $count }, dernière le { $date } UTC)
ui-event-kind-dissolve-subsystem = Système de lunes replié
ui-event-kind-moon-unbound = Lune libérée
ui-journal-dissolve = { $planet } : { $motif }
ui-journal-dissolve-moon = { $planet }, { $moon } : { $motif }
ui-dissolve-motif-unbound = lune non liée
ui-dissolve-motif-hill-exit = lune au-delà de la moitié du rayon de Hill (changement de schéma)
ui-dissolve-motif-intrusion = corps massif trop proche du système de lunes (changement de schéma)
ui-dissolve-motif-planet-removed = planète retirée
ui-dissolve-motif-last-moon-removed = dernière lune retirée
ui-dissolve-motif-disrupted = astre rompu
ui-row-speed-star = Vitesse par rapport à l'étoile
ui-row-distance-star = Distance à l'étoile
ui-report-parties = Projectile : { $projectile }, cible : { $target }
ui-report-catalog-asteroid = Astéroïde du catalogue
ui-notice-impact = { $parties }. { $text }
ui-reports-button = Rapports
ui-reports-button-hint = Consulter les rapports de données de la partie
ui-reports-title = Rapports
ui-reports-filter = Type
ui-reports-all-types = Tous les types
ui-reports-empty = Aucun rapport pour l'instant.
ui-reports-row = { $type } · { $date }
ui-reports-unavailable = { $bodies } — rapport non disponible
ui-reports-absorbed = Astéroïdes absorbés : { $body } (nombre : { $count })
