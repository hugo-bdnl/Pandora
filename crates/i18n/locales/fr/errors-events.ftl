# Messages d'erreur et de rapport français de `pandora-events` et des événements (U3b).

event-unknown-kind = Le type d'événement « { $kind } » n'existe pas.
event-unsupported-version = La version { $version } du type d'événement « { $kind } » n'est pas prise en charge.
event-invalid-payload = Les paramètres de l'événement sont invalides : { $reason }
event-duplicate-id = L'identifiant d'événement { $event } est déjà pris.
event-duplicate-seq = Le numéro d'ordre { $seq } est déjà pris dans le journal.
event-duplicate-kind = Le type d'événement « { $kind } » est déjà enregistré.
event-not-a-test-mass = L'objet { $object } est statique (ni masse-test ni corps massif) : cet événement ne s'applique qu'aux corps dynamiques.
event-out-of-bounds =
    { $quantity ->
        [mass] La masse saisie ({ $value } kg) est hors des bornes physiques acceptées.
        [radius] Le rayon saisi ({ $value } m) est hors des bornes physiques acceptées.
        [gm] Le paramètre gravitationnel GM saisi ({ $value } m³/s²) est hors des bornes physiques acceptées.
        [position] La position saisie ({ $value } m) est hors des bornes physiques acceptées.
        [velocity] La vitesse saisie ({ $value } m/s) est hors des bornes physiques acceptées.
        [distance] La distance au Soleil saisie ({ $value } m) est hors de l'intervalle admis pour cette masse.
        [system-distance] Ce système serait à { $value } m d'un autre système isolé : trop près.
        [longitude] La longitude saisie ({ $value } rad) n'est pas un angle valide.
        [latitude] La latitude saisie ({ $value } rad) doit être entre -90 et 90°.
       *[other] La valeur saisie pour { $quantity } ({ $value }) est hors des bornes physiques acceptées.
    }
event-aim-unavailable = Le tir visé n'est pas disponible ici : le bac à sable de simulation manque.
event-aim-failed = Le tir visé n'aboutit pas : { $reason }

event-requires-n-body = Cette commande demande la simulation N-corps : repassez la région de l'astre { $object } en N-corps.
event-visitor-too-slow = Trop lent : l'objet resterait lié au Soleil. Vitesse d'arrivée minimale : 1 km/s.
event-visitor-impact-expected = Impact prévu avec { $body }
event-warning-fidelity-non-gravity = Non modélisé : planètes, force non gravitationnelle, contacts.
event-visitor-not-modelled = Non modélisé : planètes, contacts.
event-report-impact = Rapport d'impact
event-report-spawn = Rapport de création d'un corps
event-report-system = Rapport de système
event-report-tidal = Avertissement de limite de marée
event-report-disruption = Rupture d'un astre
event-warning-disruption-dispersal = Amas de débris. Dispersion non calculée.
event-warning-disruption-two-clusters = Passage rapide : deux amas, l'un lié, l'autre échappé. Vitesses approchées.
event-warning-disruption-off-model = hors modèle — Le modèle ne prévoit pas cet événement
event-report-massive = Rapport de modification d'un corps massif
event-report-set-fidelity = Rapport de changement de fidélité

event-warning-star-mass-range = Masse d'étoile hors du domaine des relations stellaires d'Eker et al. (2018), de 0,179 à 31 M☉ : valeurs extrapolées, donc spéculatives.
event-warning-nonstellar-giant = Corps non stellaire de plus de 0,179 M☉ : le rayon à densité constante n'a pas de fondement physique et aucun modèle d'objet compact n'existe.
event-warning-radius-below-schwarzschild = Rayon inférieur au rayon de Schwarzschild (2 GM / c²) : hors du domaine de validité de la gravité newtonienne avec termes 1PN.
event-warning-1pn-terms-omitted = Une masse dépasse 1 % de celle du primaire : les termes post-newtoniens (1PN) entre corps massifs sont omis et ne sont plus négligeables.
event-warning-1pn-out-of-domain = GM/(c² r) ou v²/c² dépasse 10⁻³ : hors du domaine de validité de la correction 1PN.
event-warning-test-mass-accuracy = Le corps central de la région a maintenant un GM supérieur au double de celui du Soleil : la précision annoncée pour les masses-tests (astéroïdes, comètes) n'est plus garantie ; elles restent simulées.
event-warning-fidelity-not-modelled = Cette région n'est plus simulée en N-corps (conique de Kepler ou état figé) : les interactions entre ses corps ne sont pas modélisées. L'erreur accumulée reste après le retour en N-corps.
