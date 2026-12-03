//! P8e, CA-72 / ENF-19 : fuzz de l'import de scénario (`pandora_scenario::parse`), plan-p8.md § 2.5 et § P8e.
//!
//! Fuzzer à mutations écrit ici, sans dépendance nouvelle (option D du plan) : générateur SplitMix64 local, graine
//! `PANDORA_FUZZ_SEED` (1 par défaut) écrite dans la sortie, durée `PANDORA_FUZZ_SECONDS` (600 par défaut). Corpus
//! construit en code (pas de fichier de 5 Mo dans git) : un scénario valide avec un événement de chaque type
//! d'utilisateur, et les cas de refus d'ADR-0014. Mutations : octets (bit, octet sensible, insertion, suppression,
//! duplication, troncature, croisement, mot du dictionnaire) et JSON (nombre extrême, chaîne, clé retirée ou ajoutée,
//! élément dupliqué, imbrication accrue).
//!
//! Pour chaque entrée : `catch_unwind`, durée mesurée. Panique ou durée > 1 s : l'entrée est écrite dans
//! `fuzz-failure-<graine>-<n>.bin` (dossier `measurements/p8/`, ou `PANDORA_FUZZ_OUT_DIR`) et le fuzz s'arrête en échec.
//! Un chien de garde (fil séparé) écrit l'entrée en cours et appelle `abort` au-delà de 10 s (vrai blocage).
//!
//! Le corpus contient un export réel (`World::to_scenario`, monde échantillon) et le fichier de démo versionné ; le test
//! e3 construit un monde (`World::from_scenario`, échantillon) pour chaque entrée valide.
//!
//! Campagne CA-72 (plan § 6.1), profil `test` puis `--release` avec `PANDORA_FUZZ_SEED=2` :
//! `PANDORA_FUZZ_SEED=1 PANDORA_FUZZ_SECONDS=600 cargo nextest run -p pandora-world --locked --run-ignored
//! ignored-only -E 'test(p8e_fuzz_import_ten_minutes)' --no-capture`

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use pandora_scenario::{parse, to_bytes};
use pandora_world::snapshots::SnapshotPolicy;

#[path = "p8e_fuzz/campaign.rs"]
mod campaign;
#[path = "p8e_fuzz/corpus.rs"]
mod corpus;
#[path = "p8e_fuzz/ctx.rs"]
mod ctx;
#[path = "p8e_fuzz/mutate.rs"]
mod mutate;
mod p8b_common;

use campaign::{
    Limit, MinuteTracker, SLOW_LIMIT, Stats, compute_shortfall, env_u64, missing_variants, ms,
    run_campaign, run_one, write_outputs,
};
use corpus::corpus;
use ctx::{Ctx, limits};
use mutate::{Rng, mutated_entry, seeds};

const SMOKE_ENTRIES: u64 = 3_000;
const SMOKE_SEED: u64 = 0x0123_4567_89AB_CDEF;

// ------------------------------------------------------------------------------------------------ Tests

/// e1 : chaque cas du corpus est refusé avec sa clé (ou accepté), sans panique.
#[test]
fn p8e_corpus_cases_are_refused_with_their_key() {
    let ctx = Ctx::new();
    for c in corpus() {
        let (key, _) = catch_unwind(AssertUnwindSafe(|| run_one(&ctx, &c.input)))
            .unwrap_or_else(|_| panic!("panique sur le cas {}", c.name));
        assert_eq!(key, c.expect, "cas {}", c.name);
    }
}

/// e1 bis : le corpus seul atteint chaque variante d'`ImportError` accessible depuis des octets.
#[test]
fn p8e_corpus_reaches_every_reachable_error_variant() {
    let ctx = Ctx::new();
    let mut stats = Stats::default();
    for c in corpus() {
        stats.record(&run_one(&ctx, &c.input).0, Duration::ZERO);
    }
    assert_eq!(
        missing_variants(&stats),
        Vec::<&str>::new(),
        "clés atteintes : {:?}",
        stats.keys
    );
    assert!(stats.reached("ok"));
}

/// e2 : graine fixe, 3 000 entrées mutées après le corpus ; aucune panique, résultat identique d'une exécution à l'autre.
#[test]
fn p8e_fuzz_smoke_fixed_seed() {
    let ctx = Ctx::new();
    let first = run_campaign(
        &ctx,
        SMOKE_SEED,
        &Limit::Entries(corpus().len() as u64 + SMOKE_ENTRIES),
    );
    let second = run_campaign(
        &ctx,
        SMOKE_SEED,
        &Limit::Entries(corpus().len() as u64 + SMOKE_ENTRIES),
    );
    for s in [&first, &second] {
        assert_eq!(s.failure, None);
        assert_eq!(s.roundtrip_failures, Vec::<String>::new());
    }
    assert_eq!(
        (first.entries, first.accepted, &first.keys),
        (second.entries, second.accepted, &second.keys)
    );
    assert!(
        first.accepted > 0 && first.keys.len() > 5,
        "{:?}",
        first.keys
    );
    eprintln!(
        "graine {SMOKE_SEED:#x} : {:?}, {} entrées",
        first.keys, first.entries
    );
}

/// e3 : chaque entrée valide du corpus passe par `parse`, `to_bytes` -> `parse`, puis `World::from_scenario` sur
/// l'échantillon : `Ok` ou `Err`, jamais de panique. L'export réel et la démo doivent donner un monde (`Ok`).
#[test]
fn p8e_valid_corpus_entries_build_or_refuse_cleanly() {
    let ctx = Ctx::new();
    let lim = limits();
    let env = p8b_common::Env::load();
    let mut built = Vec::new();
    for c in corpus().into_iter().filter(|c| c.expect == "ok") {
        let (mut scenario, _) =
            parse(&c.input, &ctx.reg, &lim).unwrap_or_else(|e| panic!("{} : {e}", c.name));
        let out = to_bytes(&scenario).unwrap_or_else(|e| panic!("{} : export {e}", c.name));
        let (again, _) =
            parse(&out, &ctx.reg, &lim).unwrap_or_else(|e| panic!("{} : réimport {e}", c.name));
        assert_eq!(again.events.len(), scenario.events.len(), "{}", c.name);
        // Seul l'échantillon est chargeable partout : le fichier de démo (jeu complet) est lu comme l'échantillon.
        scenario.test_mass_set = Some(pandora_scenario::TestMassSetName::Sample);
        let result = catch_unwind(AssertUnwindSafe(|| {
            pandora_world::World::from_scenario(
                p8b_common::registries(),
                &env.build(1, SnapshotPolicy::default()),
                &scenario,
                &mut |_| {},
            )
            .map(|_| ())
        }))
        .unwrap_or_else(|_| panic!("panique de from_scenario sur le cas {}", c.name));
        if result.is_ok() {
            built.push(c.name);
        }
    }
    // Le fichier de démo n'est un cas valide qu'une fois régénéré pour E1.2 (lot 3f) ; d'ici là il est refusé (`pre-moons`).
    let required: &[&str] = if corpus::demo_is_pre_moons() {
        &["real-export-sample"]
    } else {
        &["real-export-sample", "real-demo-file"]
    };
    for name in required {
        assert!(
            built.contains(name),
            "{name} doit donner un monde : {built:?}"
        );
    }
}

/// Les mutations sont déterministes : même graine, mêmes octets.
#[test]
fn p8e_mutations_are_deterministic() {
    let seeds = seeds();
    let run = |s| {
        let mut rng = Rng(s);
        (0..200)
            .map(|_| mutated_entry(&mut rng, &seeds))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(7), run(7));
    assert_ne!(run(7), run(8));
}

/// m2 de la revue P8 : la colonne `max_ms` du CSV est le maximum des entrées de la minute, pas le maximum global.
#[test]
fn p8e_minute_maximum_is_the_maximum_of_that_minute() {
    let ms = Duration::from_millis;
    let mut t = MinuteTracker::default();
    t.observe(1, ms(900), 10);
    t.observe(2, ms(1), 59);
    t.observe(3, ms(2), 61); // ferme la minute 1 (maximum 900 ms)
    t.observe(4, ms(3), 100);
    t.observe(5, ms(4), 121); // ferme la minute 2 (entrées 4 et 5 : maximum 4 ms)
    t.observe(6, ms(5), 130);
    let minutes = t.finish(6);
    assert_eq!(
        minutes,
        vec![(3, ms(900)), (2, ms(4)), (1, ms(5))],
        "{minutes:?}"
    );
}

/// m2 : une minute entière sans entrée (machine en veille) apparaît comme une minute vide, pas comme une absence.
#[test]
fn p8e_a_gap_shows_as_empty_minutes() {
    let mut t = MinuteTracker::default();
    t.observe(100, Duration::from_millis(1), 59);
    t.observe(101, Duration::from_millis(1), 400); // six minutes plus tard
    let minutes = t.finish(101);
    let counts: Vec<u64> = minutes.iter().map(|(n, _)| *n).collect();
    assert_eq!(counts, vec![101, 0, 0, 0, 0, 0, 0], "{minutes:?}");
}

fn stats_with(counts: &[u64], elapsed_s: u64) -> Stats {
    Stats {
        minutes: counts
            .iter()
            .map(|n| (*n, Duration::from_millis(1)))
            .collect(),
        elapsed: Duration::from_secs(elapsed_s),
        ..Stats::default()
    }
}

/// m3 : la campagne exige du calcul réel, pas seulement une horloge écoulée.
#[test]
fn p8e_campaign_requires_real_compute_in_every_minute() {
    // Dix minutes pleines et une fraction : accepté (le plancher est 10 % de la médiane).
    let steady = [100_000; 10];
    let with_partial: Vec<u64> = steady.iter().copied().chain([5]).collect();
    assert_eq!(
        compute_shortfall(&stats_with(&with_partial, 600), 600),
        None
    );
    // Une minute à 11 % de la médiane passe, à 9 % échoue.
    let mut dip = with_partial.clone();
    dip[4] = 11_000;
    assert_eq!(compute_shortfall(&stats_with(&dip, 600), 600), None);
    dip[4] = 9_000;
    let why = compute_shortfall(&stats_with(&dip, 600), 600).expect("minute creuse refusée");
    assert!(why.contains("minute 5"), "{why}");
    // Mise en veille : six minutes de calcul, puis rien (le cas de la première campagne du profil `test`).
    let asleep: Vec<u64> = [100_000; 6].into_iter().chain([0; 4]).chain([1]).collect();
    let why = compute_shortfall(&stats_with(&asleep, 600), 600).expect("veille refusée");
    assert!(why.contains("minute 7"), "{why}");
    // Moins de minutes complètes que la durée demandée.
    let short: Vec<u64> = [100_000; 6].into_iter().chain([5]).collect();
    assert!(compute_shortfall(&stats_with(&short, 600), 600).is_some());
    // Campagnes de moins d'une minute (essais, `Limit::Entries`) : aucun contrôle par minute.
    assert_eq!(compute_shortfall(&stats_with(&[7], 5), 5), None);
}

/// e4 : campagne CA-72 (plan § 6.1). `#[ignore]` : durée et graine par `PANDORA_FUZZ_SECONDS` et `PANDORA_FUZZ_SEED`.
#[test]
#[ignore = "campagne de 10 minutes (CA-72), lancée par le sous-lot P8f ; voir la commande en tête du fichier"]
fn p8e_fuzz_import_ten_minutes() {
    let (seed, seconds) = (
        env_u64("PANDORA_FUZZ_SEED", 1),
        env_u64("PANDORA_FUZZ_SECONDS", 600),
    );
    let stats = run_campaign(
        &Ctx::new(),
        seed,
        &Limit::Time(Duration::from_secs(seconds)),
    );
    write_outputs(&stats, seed, seconds);
    eprintln!(
        "graine {seed} : {} entrées en {:.0} s ({:.0}/s), max {:.3} ms, refus {:?}",
        stats.entries,
        stats.elapsed.as_secs_f64(),
        stats.entries as f64 / stats.elapsed.as_secs_f64(),
        ms(stats.max),
        stats.keys
    );
    assert_eq!(stats.failure, None, "graine {seed}");
    assert_eq!(stats.roundtrip_failures, Vec::<String>::new());
    assert!(stats.max <= SLOW_LIMIT, "durée maximale {:?}", stats.max);
    assert!(stats.elapsed >= Duration::from_secs(seconds));
    // m3 : du calcul réel dans chaque minute (une mise en veille de la machine ne fait pas réussir la campagne).
    assert_eq!(compute_shortfall(&stats, seconds), None, "graine {seed}");
    assert!(stats.accepted > 0, "aucune entrée acceptée");
    assert_eq!(
        missing_variants(&stats),
        Vec::<&str>::new(),
        "variantes non atteintes"
    );
}
