# Messages français de `pandora-world` (erreurs, refus, notices). Propriétaires : lots P7 et U2a.
world-out-of-range = L'instant demandé ({ $t_tdb_s }) est hors de la plage que la simulation peut atteindre.
world-channel = Le fil de simulation n'est plus joignable.
world-advance-in-progress = Avance en cours : commande disponible à l'arrivée, ou après « Arrêter ici ».
world-advance-not-future = Impossible d'avancer jusqu'au { $t_tdb_s } : la partie est déjà au { $present_tdb_s }.
world-advance-stopped = Avance arrêtée. La partie est au { $t_tdb_s }.
world-advance-inside = Cette date est à l'intérieur d'une avance de plus de 100 ans : elle n'a pas été gardée. Revenir au départ de l'avance, ou refaire une avance plus courte ?
world-advance-erased = Avance jusqu'au { $t_tdb_s } effacée. Vos autres événements restent programmés.
world-rewind-before-anchor = Impossible de revenir à { $t_tdb_s } : l'historique enregistré ne commence qu'à { $anchor_tdb_s }.
world-rewind-to-future = Impossible de revenir à { $t_tdb_s } : cet instant est postérieur à l'instant courant ({ $time_tdb_s }). Laissez l'horloge avancer ou faites un saut.
world-jump-with-test-masses = La date ne peut pas être changée par un saut : ce monde contient des masses-tests qui ne peuvent pas être recréées.
world-jump-drops-runtime-objects = Un saut vers { $target_tdb_s } repart des éphémérides et perdrait { $applied_events } événements appliqués, { $pending_events } événements en attente, { $runtime_objects } objets créés{ $created_regions ->
    [0] { "" }
   *[other] , ainsi que les systèmes isolés créés ({ $created_regions })
}. Confirmez pour continuer.
world-jump-changes-dropped = Le saut vers { $target_tdb_s } est reparti des éphémérides : { $applied_events } événements appliqués, { $pending_events } événements en attente et { $runtime_objects } objets créés{ $created_regions ->
    [0] { "" }
   *[other] , ainsi que les systèmes isolés créés ({ $created_regions }),
} ont été perdus.
world-event-not-found = L'événement { $event } n'existe pas.
world-event-not-cancellable = L'événement { $event } est une conséquence de la simulation et ne s'annule pas : annulez l'événement qui l'a causé.
world-event-before-anchor = L'événement à { $epoch_tdb_s } précède le début de l'historique enregistré ({ $anchor_tdb_s }).
world-impact-failed = L'impact causé par l'événement { $event } n'a pas pu être appliqué et les corps se recouvrent : la simulation s'arrête.
world-simulation-event-imported = L'événement { $event } est une conséquence calculée par la simulation et ne s'importe pas : il est détecté de nouveau pendant l'exécution du scénario.
world-event-removes-primary = L'objet { $object } est le primaire de sa région et ne peut pas être retiré ici.
world-event-removes-last-massive = L'objet { $object } est le dernier corps massif de sa région et ne peut pas être retiré.
world-fidelity-unknown-region = La région { $region } n'existe pas.
world-fidelity-unchanged = La région { $region } est déjà au niveau { $level }.
world-fidelity-not-alone = Un changement de fidélité doit être le seul changement de son événement.
world-fidelity-no-primary = La région { $region } n'a pas de primaire : elle ne peut pas devenir analytique.
world-fidelity-unbound-orbit = L'orbite de l'objet { $object } autour du primaire n'est pas liée : la région ne peut pas devenir analytique.
world-fidelity-no-massive-body = La région { $region } n'a aucun corps massif : elle ne peut pas devenir N-corps.
world-fidelity-static-object = L'objet { $object } est statique : la région ne peut pas devenir N-corps.
world-fidelity-primary-not-first = Le primaire { $object } n'est pas le premier objet de sa région : la région ne peut pas devenir N-corps.
world-scenario-unsupported = Ce monde ne peut pas être exporté comme scénario : il n'a pas été construit depuis les fichiers de données.
world-scenario-mismatch = Le fichier de scénario décrit quelque chose que ce monde ne sait pas reproduire ({ $what }).
world-events-unavailable = Ce monde n'a pas de registres d'événements.
world-replay-stopped = Le recalcul a été arrêté : le monde est revenu à son état d'avant.
world-event-massive-unsupported = L'événement { $event } sur un corps massif n'est pas encore pris en charge et a été ignoré.
world-event-before-present = L'événement à { $epoch_tdb_s } précède la date affichée ({ $present_tdb_s }) : il ne peut pas changer le passé.
world-publish-object-omitted = L'objet { $object } n'est pas affiché : sa position est illisible ({ $cause }).
world-publish-failed = Aucun objet n'a pu être affiché à l'instant demandé ({ $cause }) : le dernier état est affiché.
world-command-unavailable = Cette commande n'est pas encore disponible dans cette version.
world-event-historical = L'événement { $event } date d'avant le chargement de la partie : il reste visible mais ne peut plus être annulé.
world-save-mismatch = La partie est incohérente avec ce monde ({ $what }).
world-save-provenance = La provenance de l'objet { $object } est incomplète ou ne renvoie à aucun événement de la partie.
world-save-simulation-event = La partie contient l'événement { $event } produit par la simulation après la date enregistrée : elle est refusée.
world-save-halted = La simulation est arrêtée sur une erreur : la partie ne peut pas être enregistrée.
world-too-many-regions = Au plus { $max } systèmes isolés peuvent être créés.
