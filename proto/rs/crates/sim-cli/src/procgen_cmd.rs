//! Sous-commande `procgen` (spec 002 § 4.2) : sortie `pandora-procgen/1`.

use std::time::Instant;

use pandora_procgen::{VisitOrder, generate_table, params_hash};
use serde_json::{Value, json};

use crate::args::ProcgenArgs;

/// Écrit le rapport `pandora-procgen/1` dans `--out`. Toute erreur d'exécution (E/S) donne le code 1.
pub fn execute(args: &ProcgenArgs) -> Result<(), String> {
    let report = build_report(args);
    let text = serde_json::to_string_pretty(&report).map_err(|e| format!("sérialisation : {e}"))?;
    std::fs::write(&args.out, text + "\n")
        .map_err(|e| format!("écriture de `{}` : {e}", args.out.display()))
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

/// Génère la galaxie (temps mesuré : génération seule, hachage exclu) et construit le rapport.
fn build_report(args: &ProcgenArgs) -> Value {
    let start = Instant::now();
    let objects = generate_table(
        args.seed,
        args.regions,
        args.per_region,
        args.version,
        args.order,
    );
    let generation_wall_s = start.elapsed().as_secs_f64();
    json!({
        "schema": "pandora-procgen/1",
        "seed": args.seed,
        "regions": args.regions,
        "perRegion": args.per_region,
        "version": args.version,
        "order": order_label(args.order),
        "count": objects.len(),
        "paramsSha256": hex(params_hash(&objects)),
        "generationWallS": generation_wall_s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn args(order: VisitOrder, version: u32, out: PathBuf) -> ProcgenArgs {
        ProcgenArgs {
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
        assert_eq!(r["order"], "shuffle:42");
        assert_eq!(r["count"], 10_000);
        // Valeur de référence : crates/procgen/tests/reference/ref_procgen.py (seed 42, 10 x 1000, version 0).
        assert_eq!(
            r["paramsSha256"],
            "36d696bd49ad979ab4d97b2c0abd91c2f70306e3dcfc4f8ca5a075ae16780542"
        );
        assert!(r["generationWallS"].as_f64().is_some_and(|t| t >= 0.0));
    }

    #[test]
    fn execute_writes_report_and_fails_with_message_on_bad_path() {
        let dir = std::env::temp_dir().join(format!("pandora-procgen-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("répertoire temporaire");
        let out = dir.join("out.json");
        execute(&args(VisitOrder::Forward, 1, out.clone())).expect("écriture");
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(&out).expect("lecture")).expect("json");
        assert_eq!(written["version"], 1);
        assert_eq!(written["count"], 10_000);
        let bad = dir.join("absent").join("out.json");
        assert!(execute(&args(VisitOrder::Forward, 0, bad)).is_err());
        std::fs::remove_dir_all(&dir).expect("nettoyage");
    }
}
