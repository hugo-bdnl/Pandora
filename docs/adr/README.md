# Architecture Decision Records

Format : skill `writing-adr`. Un ADR accepté n'est jamais réécrit ; il est remplacé par un nouveau.

| N° | Titre | Statut |
|---|---|---|
| [0001](0001-plateforme-web-threejs.md) | Plateforme web et Three.js, sous condition d'un prototype de performance | Remplacé par ADR-0010 (2026-10-20) |
| [0002](0002-runtime-physique-worker-typescript.md) | Runtime physique TypeScript en Web Worker, interface `Integrator`, REBOUND oracle hors ligne | Accepté (2026-10-11) ; remplacé en partie par ADR-0010 |
| [0003](0003-precision-echelle-reperes.md) | Précision et échelle : SI float64, TDB, ICRF barycentrique, rendu relatif caméra, log depth | Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (reverse-Z, cellule i64 + f64) |
| [0004](0004-donnees-initiales-horizons-build.md) | Données initiales pré-calculées au build depuis JPL Horizons | Accepté (2026-10-11) ; remplacé en partie par ADR-0019 (états des masses-tests) |
| [0005](0005-systeme-evenements-extensible.md) | Système d'événements extensible : commandes typées, snapshots, rejeu | Accepté (2026-10-11) |
| [0006](0006-outillage-build-tests-hebergement.md) | Outillage : TypeScript strict, Vite, Vitest, Playwright, hébergement statique, i18n | Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (i18n, crédits conservés) |
| [0007](0007-transport-etat-arraybuffer-transferables.md) | Transport d'état Worker → rendu par `ArrayBuffer` transférables ; hébergement Cloudflare Pages | Remplacé par ADR-0010 (2026-10-20) |
| [0008](0008-propagation-masses-tests.md) | Stratégie de propagation des masses-tests, tranchée par la mesure du prototype | Accepté (2026-10-11) ; règles B/C remplacées par ADR-0009 ; fils natifs (ADR-0010) |
| [0009](0009-masses-tests-pas-decouples-blocs.md) | Masses-tests à pas découplé : anneau de polynômes, blocs dyadiques, validation par bloc | Accepté (2026-10-12) ; fils natifs (ADR-0010), règle 6 restreinte par ADR-0022 ; amendée (ADR-0029) |
| [0010](0010-plateforme-native-rust-wgpu.md) | Plateforme du moteur natif : Rust + wgpu, accès Vulkan direct par `as_hal` au besoin | Accepté (2026-10-20) |
| [0011](0011-modele-objets-extensible.md) | Modèle d'objets extensible : catégories enregistrées, grandeurs typées, magasin immuable (ENF-25) | Accepté |
| [0012](0012-provenance-par-grandeur.md) | Provenance portée par chaque grandeur et chaque objet, sources dans une table (ENF-24), précisé par ADR-0020 | Accepté |
| [0013](0013-regions-niveaux-fidelite.md) | Niveaux de fidélité : régions indépendantes, un propagateur par région (ENF-22) | Accepté ; amendée (ADR-0029) |
| [0014](0014-format-scenario-json-versionne.md) | Format de scénario : JSON versionné, types serde stricts, validation à la frontière (EF-31, EF-32) | Accepté ; amendée (ADR-0029 ; lot 1g, 2026-12-03) |
| [0015](0015-politique-snapshots-natif.md) | Politique de snapshots du moteur natif : cache borné à 512 Mio (EF-08, ENF-04), précisé par ADR-0021 | Accepté ; amendée (ADR-0029) |
| [0016](0016-i18n-fluent.md) | Internationalisation : Project Fluent (`fluent-bundle`), ressources intégrées (EF-33) | Accepté |
| [0017](0017-scenarios-mesure-binaire-lab.md) | Scénarios de mesure dans un binaire séparé `pandora-lab` (P-4) ; profilage Tracy hors du build livré | Accepté |
| [0018](0018-ephemerides-horizons-maintenu-anise-differe.md) | Éphémérides en E1.1 : ADR-0004 maintenu, ANISE + DE440 différés (P-1) | Accepté |
| [0019](0019-masses-tests-binaire-f64-hors-git.md) | États des masses-tests en binaire f64, générés hors git (cache local), échantillon versionné (D47) | Accepté (2026-10-28) |
| [0020](0020-provenance-etat-derive-epoque.md) | Entrée de `Provenance::Derived` à une époque, pour les états dérivés (précise ADR-0012) | Accepté |
| [0021](0021-journal-evenements-monde-annulation.md) | Journal d'événements propre au monde : `Rewind` ne le touche pas, `Cancel` toujours possible (précise ADR-0005 et ADR-0014, remplace en partie ADR-0015 § 1) | Accepté ; amendée (ADR-0029) |
| [0022](0022-evenements-masses-tests-sans-synchronisation-globale.md) | Événements sur masses-tests sans synchronisation globale (remplace en partie ADR-0009 règle 6) | Accepté ; amendée (ADR-0029) |
| [0023](0023-contacts-evenements-simulation-natif.md) | Contacts et événements de simulation dans le monde natif (précise ADR-0009 règle 5, ADR-0021 règle 8, ADR-0022 points 6 et 7) | Accepté (2026-11-11) ; amendée (ADR-0029) |
| [0024](0024-provenance-grandeur-recalculee-par-evenement.md) | Provenance d'une grandeur recalculée par une loi lors d'un événement : `Modified { rule }` posé par le noyau (précise ADR-0012) | Accepté |
| [0025](0025-catalogue-etoiles-binaire-versionne.md) | Catalogue d'étoiles en binaire versionné, généré par `tools/data/` (EF-43, lot R3) | Accepté |
| [0026](0026-cible-hdr-rgba32float.md) | Cible HDR en `Rgba32Float` : Soleil et étoiles de G ≤ 10 dans la même image (lot R3) | Accepté |
| [0027](0027-partie-instantanee-etat-complet.md) | Partie instantanée : état complet du monde à l'instant de la sauvegarde, reprise bit-identique (EF-31b, D82 ; complète ADR-0014, précise ADR-0021 règle 5) | Accepté ; amendée (ADR-0029 ; lot 1g, 2026-12-03) |
| [0028](0028-vue-publication-hors-verrou-monde.md) | Vue de publication immuable : le fil de rendu lit les positions sans le verrou du monde, plan de lecture par vue (D94, CA-84) | Accepté ; amendée (ADR-0029) |
| [0029](0029-sous-systemes-planetocentriques-lunes.md) | Lunes d'E1.2 en sous-systèmes planétocentriques forcés par l'intégration globale, repli par dissolution du système (D100 ; précise ADR-0009, 0013, 0015, 0021, 0022, 0023, 0028) | Accepté (2026-11-25, D120) ; amendements 3 à 6 |
| [0030](0030-regions-creees-execution.md) | Régions créées à l'exécution pour un système isolé : événement `create-system`, aucune force entre régions (E2.1 lot 5, D147 ; précise ADR-0013, 0021, 0027) | Accepté (2026-12-23, D157) |
| [0031](0031-sources-lumiere-multiples.md) | Sources de lumière multiples : ombres de la source dominante de chaque astre, autres étoiles sans ombre (E2.1, D148 ; précise ADR-0011, 0028) | Accepté (2026-12-23, D157) ; amendée (D160) |
| [0032](0032-astres-crees-parametres-aspect.md) | Astres créés : événement `create-body`, valeurs liées, orbite, aspect indépendant du nom, sauvegarde inchangée (E2.1, D149, D154, D155 ; précise ADR-0011, 0012, 0027) | Accepté (2026-12-23, D157) ; amendée (D162) |
| [0033](0033-temps-au-dela-de-2076-avance-et-bond.md) | Temps au-delà de 2076 : date locale `f64` plus décalage entier en années, avance longue jusqu'en 12 077, bond de milliards d'années, sauvegardes en version 2 (E2.2a, E2.2b ; précise ADR-0015, 0021, 0027, 0029) | Proposé |
