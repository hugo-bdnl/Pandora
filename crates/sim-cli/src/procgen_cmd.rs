//! Sous-commande `procgen` (spec 002 § 4.2, CA-52) : sortie `pandora-procgen/1`. Lot P1, porté du prototype
//! (`feat/proto-departage`). Écart (D5, aucune horloge dans `sim-cli`) : plus de champ `generationWallS`.

use std::path::PathBuf;
use std::process::ExitCode;

use pandora_procgen::{GENERATOR_ID, VisitOrder, generate_table, params_hash};
use serde_json::{Value, json};

use crate::args::parse_order;
use crate::report::write_json;

/// Nombre maximal d'objets d'une exécution (2^24 : 64 octets par objet, ~1 Gio + permutation 128 Mio) ; au-delà,
/// refus (code 2).
pub const PROCGEN_MAX_COUNT: u64 = 1 << 24;

#[derive(Debug, clap::Args)]
pub struct Args {
    #[arg(long)]
    pub seed: u64,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    pub regions: u64,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    pub per_region: u64,
    #[arg(long)]
    pub version: u32,
    /// `forward`, `reverse` ou `shuffle:<graine>`.
    #[arg(long, value_parser = parse_order)]
    pub order: VisitOrder,
    #[arg(long)]
    pub out: PathBuf,
}

impl Args {
    /// Contrôle inter-arguments (refus explicite, code 2) : `regions × per_region` borné.
    pub fn validate(&self) -> Result<(), String> {
        match self.regions.checked_mul(self.per_region) {
            Some(n) if n <= PROCGEN_MAX_COUNT => Ok(()),
            _ => Err(format!(
                "regions × per-region dépasse {PROCGEN_MAX_COUNT} objets"
            )),
        }
    }
}

/// Point d'entrée : code 0, 1 (écriture impossible) ou 2 (usage).
pub fn run(args: Args) -> ExitCode {
    if let Err(message) = args.validate() {
        eprintln!("erreur d'usage : {message}");
        return ExitCode::from(2);
    }
    match write_json(&args.out, &build_report(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}

fn order_label(order: VisitOrder) -> String {
    match order {
        VisitOrder::Forward => "forward".to_string(),
        VisitOrder::Reverse => "reverse".to_string(),
        VisitOrder::Shuffle(seed) => format!("shuffle:{seed}"),
    }
}

fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Génère la table et construit le rapport.
fn build_report(args: &Args) -> Value {
    let objects = generate_table(
        args.seed,
        args.regions,
        args.per_region,
        args.version,
        args.order,
    );
    json!({
        "schema": "pandora-procgen/1",
        "generator": GENERATOR_ID,
        "seed": args.seed,
        "regions": args.regions,
        "perRegion": args.per_region,
        "version": args.version,
        "order": order_label(args.order),
        "count": objects.len(),
        "paramsSha256": hex(params_hash(&objects)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(order: VisitOrder, version: u32, out: PathBuf) -> Args {
        Args {
            seed: 42,
            regions: 10,
            per_region: 1000,
            version,
            order,
            out,
        }
    }

    #[test]
    fn report_has_expected_fields_and_reference_hash() {
        let r = build_report(&args(VisitOrder::Shuffle(42), 0, PathBuf::new()));
        assert_eq!(r["schema"], "pandora-procgen/1");
        assert_eq!(r["generator"], GENERATOR_ID);
        assert_eq!(r["order"], "shuffle:42");
        assert_eq!(r["count"], 10_000);
        // Valeur de référence : crates/procgen/tests/reference/ref_procgen.py (seed 42, 10 x 1000, version 0).
        assert_eq!(
            r["paramsSha256"],
            "36d696bd49ad979ab4d97b2c0abd91c2f70306e3dcfc4f8ca5a075ae16780542"
        );
        assert!(r.get("generationWallS").is_none(), "aucune horloge (D5)");
    }

    #[test]
    fn run_writes_the_report_and_fails_with_code_1_on_a_bad_path() {
        let dir = std::env::temp_dir().join(format!("pandora-procgen-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("répertoire temporaire");
        let out = dir.join("out.json");
        assert_eq!(
            run(args(VisitOrder::Forward, 1, out.clone())),
            ExitCode::SUCCESS
        );
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(&out).expect("lecture")).expect("json");
        assert_eq!(written["version"], 1);
        assert_eq!(written["count"], 10_000);
        let bad = dir.join("absent").join("out.json");
        assert_eq!(run(args(VisitOrder::Forward, 0, bad)), ExitCode::from(1));
        std::fs::remove_dir_all(&dir).expect("nettoyage");
    }

    #[test]
    fn oversized_tables_are_usage_errors() {
        let mut a = args(VisitOrder::Forward, 0, PathBuf::new());
        a.regions = PROCGEN_MAX_COUNT + 1;
        a.per_region = 1;
        assert!(a.validate().is_err());
        a.regions = u64::MAX;
        a.per_region = 2;
        assert!(a.validate().is_err(), "dépassement du produit");
        a.regions = 1000;
        a.per_region = 1000;
        assert!(a.validate().is_ok());
    }
}
