| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| §4.3 | marqueurs stdout | FIRST_FRAME x1, DONE x1 | FIRST_FRAME puis DONE, une fois chacun |  | PASS |  |
| CA-03 | pas de plantage (code de sortie 0) | code 0 | 0 |  | PASS |  |
| CA-28 | cpu_submit_ms plausible [drawcalls passe 1] | médiane 3.423 ms, 0 frame(s) submit > frame | médiane > 0 et cpu_submit_ms <= cpu_frame_ms |  | PASS |  |
| §4.3 | marqueurs stdout | FIRST_FRAME x1, DONE x1 | FIRST_FRAME puis DONE, une fois chacun |  | PASS |  |
| CA-03 | pas de plantage (code de sortie 0) | code 0 | 0 |  | PASS |  |
| CA-28 | cpu_submit_ms plausible [drawcalls passe 2] | médiane 3.383 ms, 0 frame(s) submit > frame | médiane > 0 et cpu_submit_ms <= cpu_frame_ms |  | PASS |  |
| §4.3 | marqueurs stdout | FIRST_FRAME x1, DONE x1 | FIRST_FRAME puis DONE, une fois chacun |  | PASS |  |
| CA-03 | pas de plantage (code de sortie 0) | code 0 | 0 |  | PASS |  |
| CA-28 | cpu_submit_ms plausible [drawcalls passe 3] | médiane 3.423 ms, 0 frame(s) submit > frame | médiane > 0 et cpu_submit_ms <= cpu_frame_ms |  | PASS |  |
| CA-28 | temps CPU de soumission médian (drawcalls, 3 passes) | 3.423 ms | consigné |  | INFO | passes: 3.423, 3.383, 3.423 |
