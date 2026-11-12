# CA-45 : décomposition (monde seul, sans hôte ni présentation)

- Machine : AMD Ryzen 5 5500 (6 coeurs, 12 fils logiques), 16 Go de RAM, Windows 11 Pro 10.0.26300, profil release.
- État de la machine : machine de développement NON mise au repos : session interactive ouverte, autres processus présents, charge non mesurée.
- Commit : `00801e119dbbea5cd55a3f3b3af172453096531d` (13 fichier(s) modifié(s) ou non suivi(s) : fichiers de P6f).
- Commande : `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(decomposition_of_event)' --no-capture`.
- Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, 6 fils, départ au 1er janvier 1976.

Débit du monde, 6 fils, tranches de 32 j : 3 années en [0.405, 0.394, 0.415] s ; 2.408 à 2.541 an/s.

Une image (`publish_reporting`, 14 corps et 10 000 masses-tests, verrou du monde tenu), 500 lectures : 4.571 / 3.498 / 5.744 ms (médiane / min / max).

| Événement | Application + 1 s (médiane / min / max, s) | Tranche de 32 j suivante (médiane / min / max, s) |
|---|---|---|
| (aucun : tranche de 32 j) | | 0.0346 / 0.0332 / 0.0411 |
| spawn-body MasseTest | 0.0357 / 0.0054 / 0.0426 | 0.0001 / 0.0000 / 0.0339 |
| spawn-body Massif | 0.0697 / 0.0563 / 0.1008 | 0.0001 / 0.0001 / 0.0001 |
| remove-body Massif | 0.0641 / 0.0528 / 0.0747 | 0.0001 / 0.0000 / 0.0002 |
