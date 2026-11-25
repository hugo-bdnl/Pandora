## B0-7 : lecture et snapshot

- Machine (`PANDORA_MACHINE`) : PC owner : Ryzen 5 5500, RX 6700, Windows 11 Pro
- Commit : `505303a3b`
- Processeurs logiques visibles : 12
- Profil : release

| Grandeur | Valeur | Seuil | Verdict |
|---|---|---|---|
| Objets lus par la vue (sans / avec sous-systèmes) | 14 / 26 | 14 / 26 (ADR-0029 § 7) | - |
| Lecture du prototype, boucle serrée (ms, médiane, sans / avec) | 0.0006 / 0.0012 | - | - |
| Lecture du prototype, cadence de l'hôte (pause de 6 ms ; ms, médiane, sans / avec) | 0.0013 / 0.0029 | - | - |
| Surcoût des 12 membres (ms ; boucle serrée / cadence) | 0.0006 / 0.0016 | - | - |
| Surcoût par membre (µs ; boucle serrée / cadence) | 0.05 / 0.13 | - | - |
| Projection de `latest_into`, boucle serrée (ms) = 0.26 (ADR-0028) + surcoût | 0.261 | <= 0.45 | PASS |
| Projection de `latest_into`, cadence de l'hôte (ms) = 0.55 (ADR-0028) + surcoût | 0.552 | <= 0.45 | information : le point de départ de l'ADR-0028 dépasse déjà le seuil |
| Place de snapshot, 10000 masses-tests (octets : global + sous-systèmes + masses-tests ; total ; total sans sous-systèmes) | 16848 + 26488 + 5200032 = 5243368 ; 5216880 | - | - |
| Surcoût d'une place dû aux sous-systèmes (octets) | 26488 | - | - |
| 81 places (Mio) | 405.0 | <= 512 | PASS |
