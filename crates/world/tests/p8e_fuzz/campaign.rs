//! Exécution d'une entrée, chien de garde, statistiques, campagne et fichiers de sortie.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pandora_scenario::{parse, to_bytes};

use super::corpus::corpus;
use super::ctx::{ALL_IMPORT_KEYS, Ctx, UNREACHABLE_FROM_BYTES, limits};
use super::mutate::{Rng, mutated_entry, seeds};

pub const SLOW_LIMIT: Duration = Duration::from_secs(1);
const HANG_LIMIT: Duration = Duration::from_secs(10);

// ------------------------------------------------------------------------------------------------ Exécution d'une entrée

/// Clés enregistrées pour une entrée : `ok`, ou la clé de l'erreur (et `clé/cause` pour un événement).
pub fn run_one(ctx: &Ctx, input: &[u8]) -> (String, Option<String>) {
    let lim = limits();
    match parse(input, &ctx.reg, &lim) {
        Ok((scenario, warnings)) => {
            warnings
                .iter()
                .for_each(|w| drop((w.message_key(), w.message_args())));
            let roundtrip = to_bytes(&scenario)
                .map_err(|e| format!("export refusé : {e}"))
                .and_then(|out| {
                    parse(&out, &ctx.reg, &lim)
                        .map(|_| ())
                        .map_err(|e| format!("réimport : {e}"))
                });
            ("ok".to_owned(), roundtrip.err())
        }
        Err(e) => {
            drop((e.to_string(), e.message_args()));
            (e.message_key().to_owned(), None)
        }
    }
}

struct Watch {
    started_ms: AtomicU64,
    index: AtomicU64,
    input: Mutex<Vec<u8>>,
    stop: AtomicBool,
}

fn out_dir() -> PathBuf {
    std::env::var_os("PANDORA_FUZZ_OUT_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../measurements/p8"),
        PathBuf::from,
    )
}

fn write_failure(seed: u64, label: &str, input: &[u8]) -> PathBuf {
    let path = out_dir().join(format!("fuzz-failure-{seed}-{label}.bin"));
    let _ = std::fs::create_dir_all(out_dir());
    std::fs::write(&path, input).expect("écriture de l'entrée fautive");
    path
}

/// Chien de garde : une entrée qui dure plus de [`HANG_LIMIT`] est écrite, puis le processus est abandonné.
fn spawn_watchdog(watch: Arc<Watch>, seed: u64, clock: Instant) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !watch.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
            let started = watch.started_ms.load(Ordering::Acquire);
            let now = clock.elapsed().as_millis() as u64;
            if started != 0 && now.saturating_sub(started - 1) > HANG_LIMIT.as_millis() as u64 {
                let n = watch.index.load(Ordering::Relaxed);
                let input = watch.input.lock().map(|g| g.clone()).unwrap_or_default();
                let path = write_failure(seed, &format!("{n}-hang"), &input);
                eprintln!("BLOCAGE > 10 s : entrée écrite dans {}", path.display());
                std::process::abort();
            }
        }
    })
}

// ------------------------------------------------------------------------------------------------ Campagne

#[derive(Default)]
pub struct Stats {
    pub entries: u64,
    pub accepted: u64,
    pub keys: BTreeMap<String, u64>,
    pub buckets: BTreeMap<u32, u64>,
    pub max: Duration,
    pub minutes: Vec<(u64, Duration)>,
    pub roundtrip_failures: Vec<String>,
    pub failure: Option<String>,
    pub elapsed: Duration,
}

/// Bucket d'une durée en microsecondes : exact sous 4 us, sinon quatre buckets par octave (entiers seulement).
fn bucket_of(us: u64) -> u32 {
    if us < 4 {
        return us as u32;
    }
    let octave = 63 - us.leading_zeros();
    octave * 4 + ((us >> (octave - 2)) & 3) as u32
}

fn bucket_upper_us(bucket: u32) -> u64 {
    if bucket < 4 {
        return u64::from(bucket) + 1;
    }
    let (octave, sub) = (bucket / 4, u64::from(bucket % 4));
    (5 + sub) << (octave - 2)
}

impl Stats {
    pub fn record(&mut self, key: &str, took: Duration) {
        self.entries += 1;
        self.accepted += u64::from(key == "ok");
        *self.keys.entry(key.to_owned()).or_default() += 1;
        *self
            .buckets
            .entry(bucket_of(took.as_micros() as u64))
            .or_default() += 1;
        self.max = self.max.max(took);
    }

    /// Majorant du 99e centile (bucket logarithmique, quatre par octave).
    pub fn p99(&self) -> Duration {
        let mut left = self.entries.div_ceil(100);
        for (bucket, count) in self.buckets.iter().rev() {
            if *count >= left {
                return Duration::from_micros(bucket_upper_us(*bucket));
            }
            left -= count;
        }
        Duration::ZERO
    }

    pub fn reached(&self, key: &str) -> bool {
        self.keys.get(key).is_some_and(|n| *n > 0)
    }
}

/// Minutes de la campagne : (entrées, durée maximale d'UNE entrée de la minute). Une minute sans entrée (machine en
/// veille) est enregistrée vide, jamais omise.
#[derive(Default)]
pub struct MinuteTracker {
    start_entries: u64,
    max: Duration,
    done: Vec<(u64, Duration)>,
}

impl MinuteTracker {
    /// Une entrée vient de finir : `entries` entrées au total, durée `took`, `elapsed_s` secondes depuis le début. La
    /// minute que cette entrée ferme (si elle en ferme une) la compte.
    pub fn observe(&mut self, entries: u64, took: Duration, elapsed_s: u64) {
        self.max = self.max.max(took);
        while elapsed_s / 60 > self.done.len() as u64 {
            self.done.push((entries - self.start_entries, self.max));
            (self.start_entries, self.max) = (entries, Duration::ZERO);
        }
    }

    /// Ajoute la minute en cours (partielle) et rend toutes les minutes.
    pub fn finish(mut self, entries: u64) -> Vec<(u64, Duration)> {
        self.done.push((entries - self.start_entries, self.max));
        self.done
    }
}

/// Part de la médiane d'entrées par minute en dessous de laquelle une minute n'a pas fait de calcul réel (m3).
const MINUTE_FLOOR_PERCENT: u64 = 10;

/// m3 de la revue P8 : une campagne de `seconds` s doit avoir `seconds / 60` minutes complètes, chacune au-dessus de
/// 10 % de la médiane des entrées par minute. Une mise en veille de la machine (l'horloge avance, le calcul s'arrête)
/// ne fait donc pas réussir la campagne. `None` si le calcul est réel ; sinon la raison. Pas de contrôle sous 60 s.
pub fn compute_shortfall(stats: &Stats, seconds: u64) -> Option<String> {
    if seconds < 60 {
        return None;
    }
    let complete = &stats.minutes[..stats.minutes.len().saturating_sub(1)];
    let wanted = usize::try_from(seconds / 60).unwrap_or(usize::MAX);
    if complete.len() < wanted {
        return Some(format!(
            "{} minutes complètes enregistrées au lieu de {wanted}",
            complete.len()
        ));
    }
    let mut counts: Vec<u64> = complete.iter().map(|(n, _)| *n).collect();
    counts.sort_unstable();
    let floor = counts[counts.len() / 2] * MINUTE_FLOOR_PERCENT / 100;
    complete
        .iter()
        .position(|(n, _)| *n < floor)
        .map(|i| {
            format!(
                "minute {} : {} entrées, sous le plancher de {floor} (10 % de la médiane) : calcul interrompu ?",
                i + 1,
                complete[i].0
            )
        })
}

pub enum Limit {
    Entries(u64),
    Time(Duration),
}

pub fn run_campaign(ctx: &Ctx, seed: u64, limit: &Limit) -> Stats {
    let clock = Instant::now();
    let watch = Arc::new(Watch {
        started_ms: AtomicU64::new(0),
        index: AtomicU64::new(0),
        input: Mutex::new(Vec::new()),
        stop: AtomicBool::new(false),
    });
    let dog = spawn_watchdog(Arc::clone(&watch), seed, clock);
    let (seeds, mut rng, mut stats) = (seeds(), Rng(seed), Stats::default());
    let mut queue: Vec<Vec<u8>> = corpus().into_iter().map(|c| c.input).collect();
    queue.reverse();
    let mut minutes = MinuteTracker::default();
    loop {
        let done = match limit {
            Limit::Entries(n) => stats.entries >= *n && queue.is_empty(),
            Limit::Time(d) => clock.elapsed() >= *d && queue.is_empty(),
        };
        if done || stats.failure.is_some() {
            break;
        }
        let input = queue
            .pop()
            .unwrap_or_else(|| mutated_entry(&mut rng, &seeds));
        let took = one_entry(ctx, &watch, clock, seed, &input, &mut stats);
        minutes.observe(stats.entries, took, clock.elapsed().as_secs());
    }
    stats.minutes = minutes.finish(stats.entries);
    watch.stop.store(true, Ordering::Relaxed);
    dog.join().expect("chien de garde");
    stats.elapsed = clock.elapsed();
    stats
}

/// Exécute une entrée et rend sa durée (la durée maximale par minute du CSV vient d'ici, pas de `stats.max`).
fn one_entry(
    ctx: &Ctx,
    watch: &Watch,
    clock: Instant,
    seed: u64,
    input: &[u8],
    stats: &mut Stats,
) -> Duration {
    watch.index.store(stats.entries, Ordering::Relaxed);
    *watch.input.lock().expect("verrou") = input.to_vec();
    let begin = Instant::now();
    watch
        .started_ms
        .store(clock.elapsed().as_millis() as u64 + 1, Ordering::Release);
    let result = catch_unwind(AssertUnwindSafe(|| run_one(ctx, input)));
    let took = begin.elapsed();
    watch.started_ms.store(0, Ordering::Release);
    let n = stats.entries;
    match result {
        Err(_) => {
            let path = write_failure(seed, &format!("{n}-panic"), input);
            stats.failure = Some(format!(
                "panique, entrée {n} écrite dans {}",
                path.display()
            ));
            stats.record("panic", took);
        }
        Ok((key, roundtrip)) => {
            stats.record(&key, took);
            if let Some(why) = roundtrip {
                stats.roundtrip_failures.push(format!("entrée {n} : {why}"));
            }
            if took > SLOW_LIMIT {
                let path = write_failure(seed, &format!("{n}-slow"), input);
                stats.failure = Some(format!(
                    "{took:?} > 1 s, entrée {n} écrite dans {}",
                    path.display()
                ));
            }
        }
    }
    took
}

pub fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

pub fn missing_variants(stats: &Stats) -> Vec<&'static str> {
    ALL_IMPORT_KEYS
        .iter()
        .copied()
        .filter(|k| !UNREACHABLE_FROM_BYTES.contains(k) && !stats.reached(k))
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

pub fn write_outputs(stats: &Stats, seed: u64, seconds: u64) {
    let profile = if cfg!(debug_assertions) {
        "test"
    } else {
        "release"
    };
    let machine = std::env::var("PANDORA_FUZZ_MACHINE")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "inconnue".to_owned());
    let dirty = if git_output(&["status", "--porcelain"]).is_empty() {
        ""
    } else {
        " (arbre modifié)"
    };
    let mut md = format!("# Fuzz de l'import de scénario (CA-72, ENF-19) : profil {profile}\n\n");
    let _ = writeln!(
        md,
        "- graine : {seed}\n- durée demandée : {seconds} s ; mesurée : {:.1} s",
        stats.elapsed.as_secs_f64()
    );
    let _ = writeln!(
        md,
        "- entrées : {} ; acceptées : {}",
        stats.entries, stats.accepted
    );
    let _ = writeln!(
        md,
        "- durée maximale par entrée : {:.3} ms ; p99 (majorant) : {:.3} ms",
        ms(stats.max),
        ms(stats.p99())
    );
    let _ = writeln!(
        md,
        "- panique ou entrée > 1 s : {}",
        stats.failure.as_deref().unwrap_or("aucune")
    );
    let _ = writeln!(
        md,
        "- commit : {}{dirty}\n- machine : {machine}\n- profil : {profile}",
        git_output(&["rev-parse", "HEAD"])
    );
    let _ = writeln!(
        md,
        "- variantes manquantes : {:?}\n\n## Refus par clé\n",
        missing_variants(stats)
    );
    for (k, n) in &stats.keys {
        let _ = writeln!(md, "- `{k}` : {n}");
    }
    let mut csv = String::from("minute,entries,max_ms\n");
    for (i, (n, max)) in stats.minutes.iter().enumerate() {
        let _ = writeln!(csv, "{},{n},{:.3}", i + 1, ms(*max));
    }
    let dir = out_dir();
    std::fs::create_dir_all(&dir).expect("dossier de sortie");
    std::fs::write(dir.join(format!("fuzz-import-{profile}.md")), md).expect("md");
    std::fs::write(dir.join(format!("fuzz-import-{profile}.csv")), csv).expect("csv");
}

pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
