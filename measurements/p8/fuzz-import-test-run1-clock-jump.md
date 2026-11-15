# Fuzz de l'import de scénario (CA-72, ENF-19) : profil test

> Exécution non retenue : mise en veille probable de la machine (6 minutes de calcul avec des entrées, puis rien ; nextest
> mesure aussi 24 118 s). Le fichier garde son nom d'origine. Le contrôle m3 de la revue P8 (chaque minute au-dessus de
> 10 % de la médiane) ferait échouer une telle campagne.

- graine : 1
- durée demandée : 600 s ; mesurée : 24118.0 s
- entrées : 22718518 ; acceptées : 554875
- durée maximale par entrée : 40.909 ms ; p99 (majorant) : 0.048 ms
- panique ou entrée > 1 s : aucune
- commit : 7ba1497c3a610552e7b4b1353ff79c10a29e63a2
- machine : AMD64 Family 25 Model 80 (12 logical processors), Windows 11 Pro 10.0.26300, rustc 1.99.0
- profil : test
- variantes manquantes : []

## Refus par clé

- `ok` : 554875
- `scenario-duplicate-id` : 261128
- `scenario-epoch-out-of-range` : 377399
- `scenario-event-invalid` : 699481
- `scenario-id-collision` : 63622
- `scenario-invalid` : 277796
- `scenario-limit-exceeded` : 365218
- `scenario-simulation-event` : 129408
- `scenario-syntax` : 19060166
- `scenario-too-large` : 1
- `scenario-unknown-format` : 405692
- `scenario-unknown-generator` : 64123
- `scenario-unsupported-version` : 459609
