# Architecture Decision Records

Format : skill `writing-adr`. Un ADR accepté n'est jamais réécrit ; il est remplacé par un nouveau.

| N° | Titre | Statut |
|---|---|---|
| [0001](0001-plateforme-web-threejs.md) | Plateforme web et Three.js, sous condition d'un prototype de performance | Remplacé par ADR-0010 (2026-10-20) |
| [0002](0002-runtime-physique-worker-typescript.md) | Runtime physique TypeScript en Web Worker, interface `Integrator`, REBOUND oracle hors ligne | Accepté (2026-10-11) ; remplacé en partie par ADR-0010 |
| [0003](0003-precision-echelle-reperes.md) | Précision et échelle : SI float64, TDB, ICRF barycentrique, rendu relatif caméra, log depth | Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (reverse-Z, cellule i64 + f64) |
| [0004](0004-donnees-initiales-horizons-build.md) | Données initiales pré-calculées au build depuis JPL Horizons | Accepté (2026-10-11) |
| [0005](0005-systeme-evenements-extensible.md) | Système d'événements extensible : commandes typées, snapshots, rejeu | Accepté (2026-10-11) |
| [0006](0006-outillage-build-tests-hebergement.md) | Outillage : TypeScript strict, Vite, Vitest, Playwright, hébergement statique, i18n | Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (i18n, crédits conservés) |
| [0007](0007-transport-etat-arraybuffer-transferables.md) | Transport d'état Worker → rendu par `ArrayBuffer` transférables ; hébergement Cloudflare Pages | Remplacé par ADR-0010 (2026-10-20) |
| [0008](0008-propagation-masses-tests.md) | Stratégie de propagation des masses-tests, tranchée par la mesure du prototype | Accepté (2026-10-11) ; règles B/C remplacées par ADR-0009 ; fils natifs (ADR-0010) |
| [0009](0009-masses-tests-pas-decouples-blocs.md) | Masses-tests à pas découplé : anneau de polynômes, blocs dyadiques, validation par bloc | Accepté (2026-10-12) ; fils natifs (ADR-0010) |
| [0010](0010-plateforme-native-rust-wgpu.md) | Plateforme du moteur natif : Rust + wgpu, accès Vulkan direct par `as_hal` au besoin | Accepté (2026-10-20) |
