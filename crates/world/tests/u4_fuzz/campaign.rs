//! Campagne du fuzz de l'hôte (U4f, plan U4 § 6.2) : deux générateurs à parts égales, un hôte réel, un résumé.
//!
//! Les entrées alternent scénario, partie. Chaque format sert d'abord son corpus fixe (celui de P8e pour le scénario,
//! `game_mutate::corpus` pour la partie), puis ses mutations. Scénario : le générateur de P8e (`#[path]`). Un scénario
//! valide qui coûterait trop cher à construire (jeu complet de masses-tests, rejeu de plus d'un an) n'est pas envoyé :
//! il est compté dans `skipped_cost` ; la mesure de ces imports est celle de P8f (jeu complet, ligne SUIVIS).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pandora_scenario::{TestMassSetName, parse};
use pandora_sim::constants::JULIAN_YEAR_S;

use crate::corpus::corpus as scenario_corpus;
use crate::ctx::{Ctx, limits};
use crate::game_mutate::{self, GameSeed, Rng};
use crate::harness::{Format, Rig, out_dir};
use crate::mutate::{self, Rng as ScenarioRng};
use crate::p8e_campaign::{MinuteTracker, Stats, compute_shortfall, ms};

/// Rejeu maximal d'un scénario envoyé à l'hôte : un an simulé de l'échantillon dure environ une seconde.
const MAX_REPLAY_S: f64 = JULIAN_YEAR_S;

/// Part des scénarios mutés produits par le générateur sémantique (le reste : octets et JSON de P8e).
const SEMANTIC_PERCENT: usize = 30;

/// Formats servis par une campagne : les deux à parts égales (CA-72), ou un seul pendant toute la durée (CA-143, lot 1g : au
/// moins 10 minutes du scénario et au moins 10 minutes de la partie, séparément).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formats {
    Both,
    Only(Format),
}

impl Formats {
    fn slots(self) -> &'static [usize] {
        match self {
            Self::Both => &[0, 1],
            Self::Only(Format::Scenario) => &[0],
            Self::Only(Format::Game) => &[1],
        }
    }
}

pub enum Limit {
    /// Nombre d'entrées MUTÉES par format, après les corpus fixes.
    Mutated(u64),
    /// Durée minimale, corpus fixes compris.
    Time(Duration),
}

/// L'entrée la plus lente d'un format (CA-143, lot 1g) : de quoi la rejouer seule. `index` est le rang de l'entrée dans la campagne
/// (le suffixe de l'étiquette `m{index}` d'une entrée mutée) ; la graine et le rang suffisent à la régénérer, les octets sont
/// gardés pour ne pas dépendre du générateur.
#[derive(Clone)]
pub struct Slowest {
    pub seed: u64,
    pub index: u64,
    pub label: String,
    pub key: String,
    pub took: Duration,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Report {
    /// Entrée la plus lente de chaque format (scénario, partie).
    pub slowest: [Option<Slowest>; 2],
    pub scenario: Stats,
    pub game: Stats,
    pub scenario_mutated_accepted: u64,
    pub game_mutated_accepted: u64,
    pub skipped_cost: BTreeMap<&'static str, u64>,
    pub presenter_max: Duration,
    pub load_max: [Duration; 2],
    pub violation: Option<String>,
    pub elapsed: Duration,
}

/// Un scénario valide trop coûteux à construire ou à rejouer : la raison, sinon `None`.
fn scenario_cost(ctx: &Ctx, input: &[u8]) -> Option<&'static str> {
    let (s, _) = parse(input, &ctx.reg, &limits()).ok()?;
    if s.test_mass_set == Some(TestMassSetName::Full) {
        return Some("full-set");
    }
    (s.present_tdb_s - s.t0_tdb_s > MAX_REPLAY_S).then_some("replay-over-one-year")
}

/// Durée de chargement au-delà de laquelle la campagne échoue (ENF-19) ; le chien de garde du banc interrompt à 10 s
/// un chargement qui ne rend pas la main.
const LOAD_LIMIT: Duration = Duration::from_secs(10);

struct Source {
    seeds: Vec<mutate::Seed>,
    scenario_rng: ScenarioRng,
    game: GameSeed,
    scenario_doc: serde_json::Value,
    game_rng: Rng,
    scenario_queue: Vec<(String, Vec<u8>)>,
    game_queue: Vec<(String, Vec<u8>)>,
}

impl Source {
    fn new(rig: &Rig, seed: u64) -> Self {
        let game = GameSeed::new(rig.reference_bytes.clone());
        let mut scenario_queue: Vec<_> = scenario_corpus()
            .into_iter()
            .map(|c| (c.name.to_owned(), c.input))
            .collect();
        let mut game_queue: Vec<_> = game_mutate::corpus(&game)
            .into_iter()
            .map(|c| (c.name.to_owned(), c.bytes))
            .collect();
        scenario_queue.reverse();
        game_queue.reverse();
        Self {
            seeds: mutate::seeds(),
            scenario_rng: ScenarioRng(seed),
            game,
            scenario_doc: serde_json::from_slice(&rig.scenario_bytes).expect("export JSON"),
            game_rng: Rng(seed ^ 0xA5A5_5A5A_DEAD_BEEF),
            scenario_queue,
            game_queue,
        }
    }

    /// Prochaine entrée du format : (étiquette, octets, mutée ?).
    fn next(&mut self, format: Format, n: u64) -> (String, Vec<u8>, bool) {
        match format {
            Format::Scenario => match self.scenario_queue.pop() {
                Some((name, bytes)) => (name, bytes, false),
                None => {
                    let bytes = if self.game_rng.below(100) < SEMANTIC_PERCENT {
                        game_mutate::semantic_scenario(&mut self.game_rng, &self.scenario_doc)
                    } else {
                        mutate::mutated_entry(&mut self.scenario_rng, &self.seeds)
                    };
                    (format!("m{n}"), bytes, true)
                }
            },
            Format::Game => self.game_queue.pop().map_or_else(
                || {
                    (
                        format!("m{n}"),
                        game_mutate::mutated_game(&mut self.game_rng, &self.game),
                        true,
                    )
                },
                |(name, bytes)| (name, bytes, false),
            ),
        }
    }

    fn queues_empty(&self, formats: Formats) -> bool {
        let scenario = self.scenario_queue.is_empty();
        let game = self.game_queue.is_empty();
        match formats {
            Formats::Both => scenario && game,
            Formats::Only(Format::Scenario) => scenario,
            Formats::Only(Format::Game) => game,
        }
    }
}

pub fn run_campaign(rig: &Rig, seed: u64, limit: &Limit) -> Report {
    run_campaign_for(rig, seed, limit, Formats::Both)
}

/// Comme [`run_campaign`] pour les formats `formats` seulement : les entrées d'un format exclu ne sont jamais envoyées.
pub fn run_campaign_for(rig: &Rig, seed: u64, limit: &Limit, formats: Formats) -> Report {
    let ctx = Ctx::new();
    let mut source = Source::new(rig, seed);
    let clock = Instant::now();
    let mut report = Report::default();
    let mut trackers = [MinuteTracker::default(), MinuteTracker::default()];
    let (mut mutated, mut turn) = ([0_u64; 2], 0_u64);
    loop {
        let done = match limit {
            Limit::Mutated(n) => {
                formats.slots().iter().all(|s| mutated[*s] >= *n) && source.queues_empty(formats)
            }
            Limit::Time(d) => clock.elapsed() >= *d && source.queues_empty(formats),
        };
        if done || report.violation.is_some() {
            break;
        }
        let (format, slot) = match formats {
            Formats::Only(format) => (format, usize::from(format == Format::Game)),
            Formats::Both if turn % 2 == 0 => (Format::Scenario, 0),
            Formats::Both => (Format::Game, 1),
        };
        turn += 1;
        if let Limit::Mutated(n) = limit
            && mutated[slot] >= *n
            && source.queues_empty(formats)
        {
            continue;
        }
        let (label, input, is_mutated) = source.next(format, turn);
        if format == Format::Scenario
            && let Some(reason) = scenario_cost(&ctx, &input)
        {
            *report.skipped_cost.entry(reason).or_default() += 1;
            mutated[slot] += u64::from(is_mutated);
            continue;
        }
        mutated[slot] += u64::from(is_mutated);
        match rig.submit(format, &input, &label) {
            Err(why) => report.violation = Some(format!("{} {label} : {why}", format.label())),
            Ok(o) if o.took > LOAD_LIMIT => {
                report.violation = Some(format!(
                    "{} {label} : chargement de {:?} > {LOAD_LIMIT:?}",
                    format.label(),
                    o.took
                ));
            }
            Ok(o) => {
                let stats = if slot == 0 {
                    &mut report.scenario
                } else {
                    &mut report.game
                };
                stats.record(&o.key, o.took);
                let accepted_mutated = u64::from(o.accepted && is_mutated);
                if slot == 0 {
                    report.scenario_mutated_accepted += accepted_mutated;
                } else {
                    report.game_mutated_accepted += accepted_mutated;
                }
                report.presenter_max = report.presenter_max.max(o.presenter_max);
                if report.slowest[slot]
                    .as_ref()
                    .is_none_or(|w| o.took > w.took)
                {
                    report.slowest[slot] = Some(Slowest {
                        seed,
                        index: turn,
                        label: label.clone(),
                        key: o.key.clone(),
                        took: o.took,
                        bytes: input.clone(),
                    });
                }
                report.load_max[slot] = report.load_max[slot].max(o.took);
                trackers[slot].observe(stats.entries, o.took, clock.elapsed().as_secs());
            }
        }
    }
    let [scenario_minutes, game_minutes] = trackers;
    let elapsed = clock.elapsed();
    report.scenario.minutes = seal_minutes(scenario_minutes, report.scenario.entries, elapsed);
    report.game.minutes = seal_minutes(game_minutes, report.game.entries, elapsed);
    report.elapsed = elapsed;
    report
}

/// Ferme les minutes de la campagne avec l'horloge de FIN, pour chaque format. `MinuteTracker::observe` ne ferme une
/// minute qu'au retour d'une entrée valide du format ; une dernière entrée qui finit avant `N x 60 s` alors que la
/// boucle s'arrête après laissait la minute N ouverte (elle comptait comme partielle : « 9 minutes complètes au lieu de
/// 10 »). Ici la minute N n'est fermée que si l'horloge a réellement atteint `N x 60 s` ; une campagne plus courte ou
/// endormie reste refusée par `compute_shortfall`. L'appel n'ajoute aucune entrée ni durée (`Duration::ZERO`).
pub fn seal_minutes(
    mut tracker: MinuteTracker,
    entries: u64,
    elapsed: Duration,
) -> Vec<(u64, Duration)> {
    tracker.observe(entries, Duration::ZERO, elapsed.as_secs());
    tracker.finish(entries)
}

/// Du calcul réel dans chaque minute, pour chaque format servi (une veille de la machine ne fait pas réussir la campagne).
pub fn shortfalls_for(report: &Report, seconds: u64, formats: Formats) -> Vec<String> {
    let with_elapsed = |stats: &Stats| {
        let mut copy = Stats {
            minutes: stats.minutes.clone(),
            ..Stats::default()
        };
        copy.elapsed = report.elapsed;
        compute_shortfall(&copy, seconds)
    };
    let all = [&report.scenario, &report.game];
    formats
        .slots()
        .iter()
        .filter_map(|s| with_elapsed(all[*s]))
        .collect()
}

// ------------------------------------------------------------------------------------------------ Sorties

fn git_output(args: &[&str]) -> String {
    std::process::Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map_or_else(|| "inconnu".to_owned(), |s| s.trim().to_owned())
}

fn format_block(
    md: &mut String,
    name: &str,
    stats: &Stats,
    mutated_accepted: u64,
    load_max: Duration,
    seconds: f64,
) {
    let _ = writeln!(
        md,
        "\n## {name}\n\n- entrées : {} ({:.0} par minute) ; acceptées : {} (dont mutées : {mutated_accepted})\n\
         - durée maximale d'un chargement : {:.1} ms ; p99 (majorant) : {:.1} ms\n\n### Refus par clé\n",
        stats.entries,
        stats.entries as f64 * 60.0 / seconds.max(1.0),
        stats.accepted,
        ms(load_max),
        ms(stats.p99()),
    );
    for (key, n) in &stats.keys {
        let _ = writeln!(md, "- `{key}` : {n}");
    }
}

/// Résumé Markdown et CSV dans `out_dir()` ; rend le texte du résumé (le journal de la campagne le cite).
pub fn write_outputs(report: &Report, seed: u64, seconds: u64, label: &str) -> String {
    let profile = if cfg!(debug_assertions) {
        "test"
    } else {
        "release"
    };
    let machine = std::env::var("PANDORA_FUZZ_MACHINE")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "inconnue".to_owned());
    let dirty = if git_output(&["status", "--porcelain", "--untracked-files=no"]).is_empty() {
        ""
    } else {
        " (arbre modifié)"
    };
    let secs = report.elapsed.as_secs_f64();
    let mut md = format!(
        "# Fuzz du chargement par l'hôte, scénario et partie (CA-72, ENF-19) : {label}, profil {profile}\n\n"
    );
    let _ = writeln!(
        md,
        "- graine : {seed}\n- durée demandée : {seconds} s ; mesurée : {secs:.1} s\n- commit : {}{dirty}\n- machine : {machine}\n\
         - attente maximale du présentateur : {:.3} ms (limite 1000 ms)\n- scénarios valides non envoyés (coût) : {:?}\n\
         - violation (plantage, chargement > 10 s, blocage de l'hôte, état modifié, clé inconnue) : {}",
        git_output(&["rev-parse", "HEAD"]),
        ms(report.presenter_max),
        report.skipped_cost,
        report.violation.as_deref().unwrap_or("aucune"),
    );
    format_block(
        &mut md,
        "Scénarios (`Import`)",
        &report.scenario,
        report.scenario_mutated_accepted,
        report.load_max[0],
        secs,
    );
    format_block(
        &mut md,
        "Parties (`LoadGame`)",
        &report.game,
        report.game_mutated_accepted,
        report.load_max[1],
        secs,
    );
    for (name, slowest) in [
        ("scénario", &report.slowest[0]),
        ("partie", &report.slowest[1]),
    ] {
        if let Some(w) = slowest {
            let _ = writeln!(
                md,
                "\n## Entrée la plus lente ({name})\n\n- graine : {} ; rang : {} ; étiquette : `{}`\n\
                 - durée : {:.1} ms ; issue : `{}`\n- taille : {} octets (partie : écrite dans `slowest-game-input.bin`)",
                w.seed,
                w.index,
                w.label,
                ms(w.took),
                w.key,
                w.bytes.len(),
            );
        }
    }
    let mut csv = String::from("format,minute,entries\n");
    for (name, stats) in [("scenario", &report.scenario), ("game", &report.game)] {
        for (i, (n, _)) in stats.minutes.iter().enumerate() {
            let _ = writeln!(csv, "{name},{},{n}", i + 1);
        }
    }
    let dir = out_dir();
    std::fs::create_dir_all(&dir).expect("dossier de sortie");
    std::fs::write(
        dir.join(format!("fuzz-host-load-{label}-{profile}.md")),
        &md,
    )
    .expect("md");
    std::fs::write(
        dir.join(format!("fuzz-host-load-{label}-{profile}.csv")),
        csv,
    )
    .expect("csv");
    // L'entrée de partie la plus lente, pour la rejouer seule (`slowest-game-input.bin`).
    if let Some(w) = &report.slowest[1] {
        std::fs::write(dir.join("slowest-game-input.bin"), &w.bytes).expect("entrée la plus lente");
    }
    md
}
