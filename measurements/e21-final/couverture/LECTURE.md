# Couverture d'E2.1 (CA-196, ENF-17) : tenue

Code de `410166e` (seuls des documents ont changé depuis). `cargo llvm-cov nextest -p pandora-sim -p pandora-events -p pandora-content
-p pandora-model -p pandora-procgen -p pandora-world --locked --no-fail-fast --no-report`, puis `cargo llvm-cov report --summary-only`
(`coverage-summary.txt`). Niveau courant seul.

- Nouveaux fichiers de physique et d'événements : chacun ≥ 82 % des lignes. Les plus bas : `events/create.rs` 82,26 %,
  `creator/scene.rs` 86,16 %, `events/create_system.rs` 88,64 %. Total des six crates : 92,30 %.
- Hors critère : `categories/appearance.rs`, table des clés de texture, 7 lignes sur 11 ; sa fonction non couverte ici est appelée par
  `pandora-app`, qui n'était pas dans la mesure.
- 1431 tests sur 1432 passés. L'échec, `u4_replay_budget::n3b_...`, est une limite de 10 s de temps réel dépassée sous
  instrumentation ; le même test passe dans la barrière normale de `410166e`.
