# Mesures indicatives d'import (plan-p8.md § 6.4, test b12)

- Commit : `79310a1` plus le test `p8f_import_size_indicative` ajouté dans `crates/world/tests/p8f_demo_scenario.rs` (commit P8f suivant).
- Machine : AMD64 Family 25 Model 80 (12 processeurs logiques), Windows 11 Pro 10.0.26300, rustc 1.99.0, profil `--release`, échantillon de 18 masses-tests.
- Médiane de 5 exécutions (l'existant `ten_thousand_events_import_in_under_a_second` est une exécution unique).
- Repère du plan : chacune < 1 s.

Commande exacte :

```text
cargo nextest run -p pandora-world --locked --release --run-ignored ignored-only -E 'test(p8f_import_size_indicative) | test(ten_thousand_events_import_in_under_a_second)' --no-capture
```

Sortie brute (extrait) :

```text
b12 : construction + 10 000 événements : 45.8756ms
test ten_thousand_events_import_in_under_a_second ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.12s
        PASS [   0.134s] (1/2) pandora-world::p8b_roundtrip ten_thousand_events_import_in_under_a_second
b12 fichier de 10 000 événements : 3570068 octets ; fichier rempli : 5000000 octets
b12 parse (10 000 événements) : 31.981 ms
b12 parse (5 Mo) : 35.250 ms
b12 EventLog::from_envelopes (10 000) : 15.987 ms
b12 World::with_event_log (10 000, monde déjà construit) : 14.271 ms
b12 World::from_scenario (construction + 10 000 événements) : 46.638 ms
test p8f_import_size_indicative ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.85s
        PASS [   0.864s] (2/2) pandora-world::p8f_demo_scenario p8f_import_size_indicative
     Summary [   1.000s] 2 tests run: 2 passed, 428 skipped
```

| Opération | Médiane de 5 | Repère | Verdict |
|---|---|---|---|
| `parse`, fichier de 10 000 événements (3 570 068 octets) | 31,98 ms | < 1 s | TENU |
| `parse`, fichier de 5 000 000 octets (MAX_BYTES, rempli d'espaces) | 35,25 ms | < 1 s | TENU |
| `EventLog::from_envelopes`, 10 000 enveloppes | 15,99 ms | < 1 s | TENU |
| `World::with_event_log`, 10 000 événements (monde déjà construit) | 14,27 ms | < 1 s | TENU |
| `World::from_scenario`, construction du monde comprise + 10 000 événements | 46,64 ms | < 1 s | TENU |
| `ten_thousand_events_import_in_under_a_second` (une exécution) | 45,88 ms | < 1 s | TENU |

Le cas pathologique de l'ancien `EventLog::with` en O(n²) (environ 5 x 10^7 clonages, plan E6) est absent : l'import de 10 000 événements coûte quelques dizaines de millisecondes.
