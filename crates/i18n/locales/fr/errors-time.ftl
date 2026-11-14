# Messages français des erreurs de temps (`TimeError`). Propriétaires : lots P4 et U2a.
time-invalid-date = { $reason ->
    [year] Cette date n'existe pas : l'année n'est pas valide.
    [month] Cette date n'existe pas : le mois n'est pas valide.
    [day] Cette date n'existe pas : le jour n'est pas valide.
    [hour] Cette date n'existe pas : l'heure n'est pas valide.
    [minute] Cette date n'existe pas : la minute n'est pas valide.
    [second] Cette date n'existe pas : la seconde n'est pas valide.
    [leap-second] Cette date n'existe pas : il n'y a pas de seconde intercalaire ce jour-là.
    [not-finite] Cette date n'existe pas : l'instant n'est pas un nombre fini.
   *[other] Cette date n'existe pas ({ $reason }).
}
time-before-leap-table = Les dates antérieures à 1972 ne sont pas prises en charge (année { $year }) : l'UTC n'a pas de table de secondes intercalaires avant.
time-invalid-warp = La vitesse du temps { $s_per_s } s/s est hors de la plage autorisée ({ $min_s_per_s } à { $max_s_per_s } s/s).
