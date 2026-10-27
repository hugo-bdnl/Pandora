# T-E3 / CA-13 : rapport sur l'arrêt par le chien de garde (E3)

## Conclusion

**La cause de l'arrêt du prototype n'a pas été reproduite et n'est pas identifiée.** Ce rapport ne prouve donc pas que
la cause est absente du code de production : il montre (1) qu'aucun arrêt ne se produit sur 50 + 25 + 24 exécutions du
code de production, (2) que les mécanismes suspects du prototype ont été supprimés ou bornés, (3) que, si un arrêt
survenait, il laisserait désormais une trace qui le localise (CA-13, deuxième volet). Le risque résiduel est chiffré
plus bas.

## Fait de départ

Prototype `proto/rs`, 1 arrêt sur 16 exécutions `drawcalls` release : échéance murale du harnais, sans stderr ni code
de sortie (`proto/results/q4-rapport-final.md` § 5 point 6, « cause inconnue »). Le chien de garde du prototype
(`proto/rs/crates/app/src/window.rs`) n'écrivait rien d'exploitable et ne démarrait qu'après `create_instance`.

## Hypothèses examinées

| # | Hypothèse | Examen | Statut |
|---|---|---|---|
| H1 | Attente GPU sans borne en fin de run : `window.rs:457` du prototype appelait `PollType::wait_indefinitely()` ; un pilote bloqué suspend le processus jusqu'au chien de garde | Le code R0 n'a plus cet appel en production (il reste seulement dans `tests/gpu_headless.rs`) ; toutes les attentes de `render` portent `GPU_WAIT_TIMEOUT` (30 s). Test statique `t_e3_gpu_waits_are_bounded` pour le garder vrai | Non démontrée comme cause ; supprimée dans le code actuel |
| H2 | Blocage à la destruction : la surface (swapchain) détruite après le device ou l'instance, ou fenêtre détruite avant la surface ; le pilote AMD peut bloquer dans le détachement de ses DLL | Ordre des champs de `DeviceState` et de `Renderer` corrigé (voir ci-dessous) ; `Drop` borné ; à l'échéance, le chien de garde fait `abort` (pas `exit`) | Plausible, non démontrée |
| H3 | Blocage de l'initialisation (chargeur Vulkan, sonde d'adaptateur) avant le démarrage du chien de garde, donc sans trace | Le prototype lançait le chien de garde après `create_instance`. Il démarre maintenant avant toute initialisation GPU | Écartée comme cause d'un arrêt *silencieux* : le chien de garde la couvre désormais |
| H4 | Blocage de `get_current_texture` (acquisition) ou de `present` en mode `immediate` | Non testable directement ; l'étape de rendu courante est exposée au chien de garde (`render=acquire`, `present`, ...) | Non écartée ; localisée si elle survient |
| H5 | Défaut du harnais (délai trop court, sortie non lue) | `run_series.py` écrit stdout/stderr dans des fichiers en direct, délai 120 s pour un run de 70,5 s, marqueurs `PANDORA_FIRST_FRAME` / `PANDORA_DONE` et `run.json` contrôlés | Non observé sur 99 exécutions |

## Tentatives de reproduction

Même scénario que le prototype : `--scenario drawcalls --duration-s 60 --warmup-s 10`, release, RX 6700, 1920x1080,
Vulkan, présentation `immediate`.

| Série | Binaire | Exécutions | Arrêts |
|---|---|---|---|
| Baseline R0, séquentielle (`baseline-r0/seq25-summary.md`) | R0 `aaaa773`, non modifié | 25 | 0 |
| Baseline R0, 3 processus en parallèle (stress GPU/CPU, `par3-worker{1,2,3}-summary.md`) | R0 `aaaa773` | 3 x 8 = 24 | 0 |
| Série CA-13 (`runs/`) | build T-E3 (ci-dessous) | 50 | 0 |

Le stress parallèle a bien chargé la machine (frames par run : 5116 à 8145 contre environ 11400 en séquentiel) sans
produire d'arrêt. **Le défaut n'a donc pas été reproduit sur le code R0, ni sous stress.** Il n'y a pas de « avant /
après » démontré : on ne peut pas affirmer que le correctif change quoi que ce soit au taux d'arrêt.

Risque résiduel : si le taux était 1/16 sur le code R0, la probabilité de 0 arrêt sur les 49 runs R0 est
(15/16)^49 ≈ 4 %, et sur 50 runs T-E3 ≈ 4 %. L'absence d'arrêt sur R0 suggère que le taux R0 est inférieur à 1/16 (le
prototype a pu avoir une cause propre, par exemple H1) ; elle ne permet pas de borner le taux de T-E3 en dessous
d'environ 6 % à 95 % de confiance (50 runs, 0 arrêt : règle des trois, 3/50).

## Ce que fait chaque changement

- `crates/app/src/phase_log.rs` : journal de phase (CA-13). Mémoire (`snapshot`, `last`) et fichier `phase.log` du
  dossier de sortie, écrit ligne par ligne sans tampon donc lisible après un processus tué. Événements : `phase`
  (transitions `startup`, `adapter`, `event_loop`, `window`, `renderer`, `source`, `frame` journalisée à la première
  frame, `finish.*`, `exit`), `heartbeat` (1 par seconde : phase, numéro de frame, étape de rendu), `watchdog`
  (échéance dépassée). Un test unitaire vérifie la survie sans flush.
- `crates/app/src/shell.rs` : le journal est ouvert et le chien de garde démarré avant toute initialisation GPU ;
  phases annoncées à chaque étape de démarrage, de la frame (`phase_log::frame(n)`) et de la fin de run (`finish.*`) ;
  le chien de garde bat le journal chaque seconde et, à l'échéance, journalise la phase, écrit sur stderr (par
  `writeln!`, car `eprintln!` panique si stderr est fermé) puis `process::abort()`. Pas
  de `process::exit` : sous Windows il appelle `ExitProcess`, qui tue d'abord les autres fils puis exécute les
  `DLL_PROCESS_DETACH` ; un pilote bloqué au détachement laisserait le processus suspendu (le symptôme E3) et un fil de
  secours n'y survivrait pas. Chemin du chien de garde : `stderr` d'abord, puis `try_lock` sur le journal, jamais de
  verrou bloquant. **Code de sortie à l'échéance : `0xC0000409` (3221226505, `STATUS_STACK_BUFFER_OVERRUN`, mesuré sur
  `std::process::abort()` sous Windows)**, non nul et différent de 1 ; `run_series.py` classe déjà tout code non nul
  comme arrêt, il n'a pas eu besoin de changer. Le chien de garde n'est pas lancé quand `force_no_adapter` est vrai
  (tests). `phase_log.rs` porte son état dans une struct `PhaseLog` ; la production n'utilise que l'instance globale,
  les tests ont chacun la leur (le test du journal ne partage plus d'état avec les tests de `shell`).
- Sortie normale (fin de boucle, `drop`, `ExitProcess` de `main`) : **non bornée**. Si le pilote bloque au détachement des
  DLL après la boucle, le chien de garde ne peut pas l'achever par un fil ; le signe est `phase=exit` en dernière ligne
  de `phase.log` (suivie de rien, sans `watchdog`).
- `crates/render/src/submit.rs` : module `stage` (un `AtomicU8`, lu par le chien de garde, écrit par le fil de rendu)
  qui dit dans quel appel se trouve le rendu (`acquire`, `timestamp_wait`, `record`, `submit`, `collect`, `present`,
  `capture`, `drain`, `shutdown`) ; ordre des champs de `Renderer` = ordre de destruction (capture, egui, graphe,
  device, fenêtre) ; `impl Drop for Renderer` : attente bornée (`GPU_WAIT_TIMEOUT`) des soumissions en vol.
- `crates/render/src/device.rs` : `DeviceState` détruit la swapchain (surface) avant le `GpuContext`.
- `crates/render/src/frame_graph.rs` : annonce des étapes `timestamp_wait`, `record`, `collect`.
- `crates/lab/tests/static_rules.rs` : test `t_e3_gpu_waits_are_bounded` (aucune attente GPU sans `timeout: Some(...)`
  dans `render`, `app` et `lab` ; alias `PollType as` et import `use ...PollType::...` interdits). Le rendu lit la simulation, ne la modifie pas : ces changements ne touchent aucun état de
  simulation.

H1 et H2 sont des correctifs préventifs fondés sur le code du prototype ; ils n'ont pas été vus fautifs en pratique.

## Série de 50 exécutions (CA-13)

- Binaire : `target-te3/release/pandora-lab.exe`, compilé le 23/10/2026 à 19:17 (`gitCommit` du `run.json` :
  `aaaa773...-dirty`), dossier `measurements/t-e3/runs/run-001` à `run-050` (stdout.txt, stderr.txt, run.json,
  frames.csv, phase.log, result.json), bilan dans `runs/summary.md` et `runs/summary.json`.
- Résultat : **50 exécutions, 0 arrêt** ; 50 codes de sortie 0 ; 50 `PANDORA_FIRST_FRAME` et `PANDORA_DONE` ; 50
  `run.json` ; dernière phase `finish.write_outputs` dans `run.json` ; 50 `stderr.txt` vides ; durée 70,51 à 70,78 s
  (médiane 70,53 s) ; 10 598 à 12 644 frames par run ; aucune ligne `watchdog` dans les `phase.log`.
- Empreinte du diff mesuré : `git diff aaaa773 -- crates/app crates/render crates/lab` tel qu'au build (19:17) **n'est
  plus reconstituable** (`app` et `lab` ont été modifiés depuis, voir ci-dessous) ; l'arbre n'était pas commité. Les
  fichiers de `render` n'ont pas changé depuis le build : sha256 de `git diff aaaa773 -- crates/render` =
  `2094090b77e02a215ee175a544b1d15adb94d2c7d85214ec37843f34bb283a33`. Pour mémoire, sha256 du diff complet
  `app` + `render` + `lab` actuel (postérieur aux corrections) :
  `b6cd18892d7ba58331d1286490223ee02f83394bdf03019354a3c883f4d1b10b` (calculé avant normalisation des fins de ligne,
  donc indicatif).
- Corrections postérieures aux 50 runs (revue indépendante) : filet de sortie du chien de garde (`abort` à la place de
  `exit` + `abort` différé, journal `try_lock`), absence de chien de garde avec `force_no_adapter`, état de `phase_log`
  par instance, test statique étendu. Elles ne touchent que le chemin d'échéance, le démarrage sans adaptateur et les
  tests ; le chemin de frame (`redraw`, `render`, `stage`) est inchangé. Le chien de garde n'a jamais tiré pendant les
  50 runs, donc son chemin d'échéance n'a pas été exercé en réel ni avant ni après (couvert par test unitaire de non-blocage).
- Correspondance binaire / code : les fichiers du diff (`app`, `render`, `lab`) datent de 18:37 à 19:07, avant la
  compilation (19:17), et rien dans `app`, `render`, `lab`, `coords` n'a changé depuis. Seuls `sim`, `sim-cli` et
  `i18n` ont été modifiés après (19:18 à 19:21, lot P1, commité en `3faf87f`). `pandora-lab` déclare `pandora-sim` en
  dépendance mais aucune source de `lab`, `app` ou `render` ne l'appelle (recherche `pandora_sim` : 0 occurrence) ;
  `i18n` est lié au binaire par `include_str!` (textes de messages), sans effet sur le rendu. Le chemin mesuré n'est
  donc pas modifié. Le champ `gitCommit` du binaire mesuré reste `aaaa773-dirty` pour cette
  raison. Aucune nouvelle série n'a été lancée.

## Décision de l'owner (D44)

CA-13 est clos sur 0 arrêt en 50 exécutions : cause non reproduite, surveillance par `phase.log` et chien de garde,
pas de nouvelle série après commit.

## Vérifications

Après les corrections : `cargo nextest run --workspace --locked` 419/419 (1 ignoré) ; `cargo test --locked -p pandora-app --lib`
5 fois de suite, 46/46 à chaque fois ; clippy `-D warnings` et `cargo fmt --check` propres. Un échec isolé de
`timestamps_alignment::gpu_samples_describe_their_own_frame` (seuils de durées GPU) a été vu une fois sur 6 exécutions
de la suite avant ces corrections, non revu depuis ; test hors du diff.

> Note de l'orchestrateur (2026-10-27) : après la revue ciblée, `heartbeat()` passe en `try_lock` (un battement sauté plutôt qu'un chien de garde bloqué). L'empreinte du diff complet ci-dessus est donc antérieure au commit ; celle de `crates/render` reste valable.
