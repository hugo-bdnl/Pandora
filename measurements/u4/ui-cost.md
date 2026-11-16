# U3g : coût de l'interface (`Ui::frame` + `tessellate`)

- **Mesure non officielle** : `PANDORA_MACHINE` n'est pas renseignée.
- État de la machine : poste de dev (VS Code ouvert), non au repos strict.
- Commit : `dfd325f1f1b4fadd2cd9e65a7efbfae5339e665f` (5 fichier(s) modifié(s) ou non suivi(s)).
- Commande : `cargo nextest run -p pandora-ui --release --locked --run-ignored ignored-only -E 'test(u3g_cost)' --no-capture`.
- 1920 x 1080, 2000 images par cas après 200 de chauffe.
- Critère : médiane <= 1.0 ms et p99 <= 1.5 ms par cas.

| Cas | Médiane (µs) | p99 (µs) | Max (µs) | Moyenne (µs) | Verdict |
|---|---|---|---|---|---|
| create_aim | 402.2 | 642.5 | 763.8 | 428.2 | TENU |
| journal_10k | 203.1 | 253.1 | 321.5 | 206.3 | TENU |
| report_40 | 446.5 | 650.7 | 910.5 | 457.5 | TENU |
| notices_64 | 894.5 | 1374.3 | 1741.8 | 916.5 | TENU |
| file_menu_open | 122.8 | 196.1 | 249.8 | 126.9 | TENU |
