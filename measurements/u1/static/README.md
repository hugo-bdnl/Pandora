# U1 : fps du produit sans manœuvre (indicatif, en attendant le § 6.3)

Date : 2026-11-14. Commit `ae0c60f`, profil `release`, machine de référence (Ryzen 5 5500, RX 6700). Lancé par
l'orchestrateur à distance : `pandora --metrics measurements/u1/static`, 45 s sans aucun geste (vue de départ D67,
vitesse du temps par défaut 1 s/s, jeu de données par défaut), fermeture propre (`CloseMainWindow`).

| Mesure (7 166 images, 1re seconde écartée) | Valeur | Seuil ENF-01 |
|---|---|---|
| Temps d'image CPU médian | 5,97 ms (167 fps) | ≥ 60 fps |
| p99 | 8,34 ms (max 12,41) | ≤ 25 ms |
| GPU médian / p99 | 2,28 / 2,36 ms | |

Ne remplace pas le § 6.3 (manœuvre de 60 s à la main, zoom 400 km ↔ 10⁵ au, rotation) : reporté à la clôture de
U2, où le plan U1 (l. 601) le rejoue déjà, avec la commande de vitesse du temps qu'U2 apporte.
