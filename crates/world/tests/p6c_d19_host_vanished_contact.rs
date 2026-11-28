//! Lot P6c2, test du plan « d15 » (tableau P6c2 : hôte, contact disparu) : conflit C15 du plan P6.
//!
//! Numéro : le plan l'appelle d15, mais `p6c_impacts_journal.rs` porte déjà un `d15_advancing_in_pieces_...` (autre
//! sujet). Ce test est donc numéroté d19 (après d18, le plus grand existant) sans toucher aux autres.
//!
//! | Test | Preuve |
//! |---|---|
//! | `d19_a_vanished_contact_cuts_the_ring_without_an_event_and_the_host_brings_the_clock_back` | un contact « disparaît » à la coupe (aucun événement, aucun impact) : la région a vidé son anneau en `t_cut` ; l'hôte, dont l'horloge est en retard sur ce premier instant lisible, la ramène à `t_cut` ; l'image à la date présentée est valide |
//!
//! Scène : météore (masse-test) qui tombe sur la Lune, impact vers 9 560 s (`p6c_failure.rs`). Le propagateur de test
//! délègue à la région N-corps, mais fait « disparaître » le premier contact : sa première résolution coupe à 95 % de
//! `t_c` (la coupe n'y trouve rien, comme `c12_*` au niveau région) et il masque ensuite les contacts. La condition de
//! l'hôte (`host.rs`, `produce`) ne tient donc que par `earliest_readable > date voulue`, jamais par `report.applied`.
//!
//! Temps : le facteur de 40 000 s/s donne 10 000 s d'avance (`LEAD_S` = 0,25 s) : la première tranche couvre le contact
//! alors que la date voulue est de l'ordre de 100 s, très en deçà de `t_cut` (~9 080 s). Une machine qui bloquerait le
//! fil de l'hôte plus de 200 ms entre l'ordre de marche et la première tranche rendrait la preuve vacueuse (le test ne
//! peut pas échouer à tort : l'horloge ne recule jamais).

mod p6c_common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use p6c_common::*;
use pandora_data::{InitialConditions, load, locate_root};
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, ModelId, StateVector, Unit};
use pandora_sim::Contact;
use pandora_sim::testmass::TestMassProps;
use pandora_world::host::{HostCommand, spawn};
use pandora_world::region::{MassiveApplied, MassiveEdit};
use pandora_world::world::{RegionBuild, WorldConfig, solar_nbody_region};
use pandora_world::{
    ContactResolution, FrameState, HostNotice, Occurrence, PropagatorSnapshot, RegionPropagator,
    World, WorldError,
};

/// Part de `t_c` où la première résolution coupe.
const CUT_FRACTION: f64 = 0.95;

struct Vanishing {
    inner: Box<dyn RegionPropagator>,
    vanished: bool,
    cut_bits: Arc<AtomicU64>,
}

impl RegionPropagator for Vanishing {
    fn fidelity(&self) -> Fidelity {
        self.inner.fidelity()
    }
    fn model(&self) -> ModelId {
        self.inner.model()
    }
    fn time_tdb_s(&self) -> f64 {
        self.inner.time_tdb_s()
    }
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        self.inner.advance_to(t_tdb_s)
    }
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.inner.state(local, t_tdb_s)
    }
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        self.inner.apply(change, local)
    }
    fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        self.inner.apply_massive(t_e_tdb_s, edits)
    }
    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        self.inner.exact_states_at(t_e_tdb_s)
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        self.inner.snapshot()
    }
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.restore(s)
    }
    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.can_restore(s)
    }
    fn occurrences_until(&mut self, t_tdb_s: f64) -> Result<Vec<Occurrence>, WorldError> {
        let occurrences = self.inner.occurrences_until(t_tdb_s)?;
        if !self.vanished {
            return Ok(occurrences);
        }
        // Le contact « disparu » ne revient pas : la région n'a plus rien à signaler.
        Ok(occurrences
            .into_iter()
            .filter(|o| !matches!(o, Occurrence::Contact(_)))
            .collect())
    }
    fn resolve_contact(&mut self, t_c_tdb_s: f64) -> Result<ContactResolution, WorldError> {
        if self.vanished {
            return self.inner.resolve_contact(t_c_tdb_s);
        }
        self.vanished = true;
        let resolution = self.inner.resolve_contact(CUT_FRACTION * t_c_tdb_s)?;
        assert!(resolution.contacts.is_empty(), "la coupe ne confirme rien");
        self.cut_bits
            .store(resolution.t_tdb_s.to_bits(), Ordering::SeqCst);
        Ok(resolution)
    }
    fn set_contact_props(&mut self, local: usize, props: TestMassProps) -> Result<(), WorldError> {
        self.inner.set_contact_props(local, props)
    }
    fn hash_into(&self, h: &mut sha2::Sha256) {
        self.inner.hash_into(h);
    }
    fn field_report(&self) -> Option<pandora_world::region::FieldReport> {
        self.inner.field_report()
    }
    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        self.inner.earliest_readable_tdb_s()
    }
    fn primary_local(&self) -> Option<usize> {
        self.inner.primary_local()
    }
    fn sweep_window_s(&self) -> Option<f64> {
        self.inner.sweep_window_s()
    }
}

fn vanishing_world(cut_bits: Arc<AtomicU64>) -> World {
    let mut objects = solar_scene();
    let strike = moon_strike(
        &objects,
        100,
        &[("mass", 5.0e8, Unit::Kg), ("radius", 50.0, Unit::M)],
        0.0,
    );
    objects.push(strike);
    let init = InitialConditions {
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        objects,
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    };
    World::new_with_factory(
        categories(),
        init,
        solar_system_origin(),
        WorldConfig {
            snapshot_policy: pandora_world::snapshots::SnapshotPolicy::default(),
            threads: 1,
        },
        move |build: &RegionBuild| {
            Ok(Box::new(Vanishing {
                inner: solar_nbody_region(build, 1)?,
                vanished: false,
                cut_bits,
            }) as Box<dyn RegionPropagator>)
        },
    )
    .expect("monde")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")))
}

#[test]
fn d19_a_vanished_contact_cuts_the_ring_without_an_event_and_the_host_brings_the_clock_back() {
    let cut_bits = Arc::new(AtomicU64::new(0));
    let world = vanishing_world(Arc::clone(&cut_bits));
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    let host = spawn(world, root, Arc::new(ds)).expect("hôte");
    host.send(HostCommand::SetWarp(40_000.0)).unwrap();
    let begun = Instant::now();
    while host.time_tdb_s() < 12_000.0 && begun.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(2));
    }
    host.send(HostCommand::Pause(true)).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    let notices = host.notices();
    let cut_s = f64::from_bits(cut_bits.load(Ordering::SeqCst));
    assert!(cut_s > 0.0, "la coupe à vide a eu lieu");
    println!("d19 : coupe à {cut_s:.3} s");
    assert!(host.time_tdb_s() >= 12_000.0, "l'avance a eu lieu");
    // Aucun événement : ni utilisateur ni impact, aucun arrêt de l'hôte.
    assert!(
        !notices
            .iter()
            .any(|n| matches!(n, HostNotice::EventApplied(_) | HostNotice::Fatal { .. })),
        "{notices:?}"
    );
    assert!(host.event_log().is_empty(), "aucun événement au journal");
    // L'horloge est ramenée au premier instant lisible : sans cela elle serait de l'ordre de la centaine de secondes.
    let (present, _) = host.present_tdb_s();
    println!("d19 : date présentée {present:.3} s (coupe {cut_s:.3} s)");
    assert!(present >= cut_s, "date présentée {present} avant la coupe");
    // Image valide à cette date : objets lus (la Lune est présente), à l'instant demandé.
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    assert!(host.latest_into(present, &mut frame), "image à la date");
    assert!(frame.objects.iter().any(|o| o.id.0 == MOON));
    assert!(frame.t_tdb_s >= cut_s);
    host.stop().unwrap();
}
