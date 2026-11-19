| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-72 | fuzz de l'hôte, 600 s, graine 3 (release) | code 124 | code 0 |  | FAIL | f2_u4_host_load_fuzz_ten_minutes            - with code 0xc0000409: Le système a détecté la saturation de la mémoire tampon dans cette application. Cette saturation pourrait permettre à un utilisateur mal intentionné de prendre le contrôle de cette application. (os error 1282) error: test run failed |
| CA-72 | résumé du fuzz |  |  |  | FAIL | aucun .md écrit (voir fuzz.log) |
