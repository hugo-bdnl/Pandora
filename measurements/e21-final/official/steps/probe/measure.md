| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| Q3-portable | [sonde] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| Q3-portable | [sonde] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [sonde] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| Q3-portable | commit embarqué du dossier portable | 410166e62168 | = 410166e62168 |  | PASS |  |
| Q3-portable | pandora.exe (SHA-256) | dceddf911dc87904... | consigné |  | INFO |  |
| Q3-portable | GPU, pilote, écran | AMD Radeon RX 6700  ; 26.12.1 (AMD proprietary shader compiler) ; 165.0 Hz ; 1920x1080 | consigné |  | INFO |  |
| Q3-portable | scène de référence E1.2 (26 corps, 12 lunes) dans les données du portable | 26 corps dont 12 lunes ; grille des sous-systèmes présente | 26 corps dont 12 lunes | EF-04 | PASS |  |
| Q3-portable | textures des lunes dans le dossier portable | 13/13 présentes | 13/13 (`<clé>.ktx2`) | CA-137 | PASS | D:\Projects\Pandora-portable\Pandora-0.0.0-e21f\assets\textures |
| Q3-portable | textures des lunes (SHA-256, 16 premiers caractères) | 13 fichiers | consigné |  | INFO | io 07a3426d16177f9e; europa 04bc169bc80f536f; ganymede 1b402ef555c639f6; callisto ffc8c586b6b915ec; titan d74d7e8700b92f6e; triton 925fd2cb3ccdbf83; charon 678c642bf7e76cec; miranda 20d5d9c1777adf27; ariel e905f3d546ff0ac2; umbriel eccff9f1a2d4e9f6; titania 5fba8e0049f84c92; oberon 51f7b626b5dd0bcc; pluto 8989e2f4a951fbc3 |
