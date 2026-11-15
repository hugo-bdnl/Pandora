# U3g : coût de l'interface (`Ui::frame` + `tessellate`)

- **Mesure non officielle** : `PANDORA_MACHINE` n'est pas renseignée.
- État de la machine : non renseigné.
- Commit : `e037aa1e2ec374d96a632b10fe4af35f6d29a425` (15 fichier(s) modifié(s) ou non suivi(s)).
- Commande : `cargo nextest run -p pandora-ui --release --locked --run-ignored ignored-only -E 'test(u3g_cost)' --no-capture`.
- 1920 x 1080, 2000 images par cas après 200 de chauffe.
- Critère : médiane <= 1.0 ms et p99 <= 1.5 ms par cas.

| Cas | Médiane (µs) | p99 (µs) | Max (µs) | Moyenne (µs) | Verdict |
|---|---|---|---|---|---|
| create_aim | 416.4 | 693.2 | 807.0 | 452.7 | TENU |
| journal_10k | 193.6 | 348.3 | 2662.8 | 207.2 | TENU |
| report_40 | 447.4 | 768.7 | 1305.6 | 477.8 | TENU |
| notices_64 | 764.8 | 984.6 | 1389.9 | 777.3 | TENU |
