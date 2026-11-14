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
ui-row-mass-system = Masse du système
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
ui-detail-system-gm = GM du système entier : la masse inclut les lunes.
provenance-reason-star-mass-out-of-range = la masse est hors de 0,179 à 31 masses solaires : la relation est extrapolée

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
ui-model-kepler-conic = Conique képlérienne (analytique)
ui-model-frozen-state = État figé
ui-model-ias15-nbody = Intégration N-corps IAS15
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
ui-time-rewind-hour = −1 h
ui-time-rewind-day = −1 j
ui-time-rewind-month = −30 j
ui-time-rewind-hint = Revenir dans l'historique enregistré ; vos événements sont conservés.
ui-time-shown = { $date } UTC
ui-time-clamped = Simulation en retard
ui-time-clamped-hint = L'instant affiché est borné : la simulation ne suit pas la vitesse demandée.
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

# Crédits (EF-34)
ui-credits-button = Crédits
ui-credits-title = Crédits et licences
ui-credits-missing = Le fichier des crédits est absent ou vide.
ui-credits-close = Fermer
