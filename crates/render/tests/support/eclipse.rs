//! États JPL (Horizons, DE441) des éclipses de référence de 2026 : Soleil, Terre et Lune aux deux nœuds journaliers qui
//! encadrent l'instant, positions ICRF barycentriques (m) et vitesses (m/s), TDB. Extraits de `data/ephemeris/2026.json`
//! (extraction Horizons du 2026-10-27, `request` du fichier) ; interpolés par un polynôme d'Hermite cubique (position et
//! vitesse aux deux nœuds ; erreur de la Lune sur 1 jour : ~3 km, estimation par (omega h)^4 / 384 x r), ce qui suffit à
//! une capture indicative (lot 2a). Générée par un script ponctuel : ne pas éditer à la main.
//!
//! Instants (D106, `docs/physics/ombres-eclipses.md` § 4) : (b) 2026-03-03 11:34:52 TDB, (a) 2026-08-12 17:47:05 TDB.

#![allow(dead_code, clippy::disallowed_methods)]

use glam::DVec3;

/// Un nœud journalier : position (m) et vitesse (m/s).
pub type Node = [f64; 6];

/// Les deux nœuds encadrant un instant, pour le Soleil, la Terre et la Lune.
pub struct Window {
    pub first_node_tdb_s: f64,
    pub sun: [Node; 2],
    pub earth: [Node; 2],
    pub moon: [Node; 2],
}

/// Interpolation d'Hermite cubique à la fraction `f` (0 à 1) du pas de 86 400 s.
pub fn hermite(nodes: &[Node; 2], f: f64) -> DVec3 {
    let h = 86_400.0;
    let (h00, h10, h01, h11) = (
        2.0 * f.powi(3) - 3.0 * f * f + 1.0,
        f.powi(3) - 2.0 * f * f + f,
        -2.0 * f.powi(3) + 3.0 * f * f,
        f.powi(3) - f * f,
    );
    let p = |n: &Node| DVec3::new(n[0], n[1], n[2]);
    let v = |n: &Node| DVec3::new(n[3], n[4], n[5]);
    p(&nodes[0]) * h00 + v(&nodes[0]) * (h10 * h) + p(&nodes[1]) * h01 + v(&nodes[1]) * (h11 * h)
}

impl Window {
    /// Soleil, Terre, Lune (m, ICRF barycentrique) à `t_tdb_s` (dans la fenêtre).
    pub fn at(&self, t_tdb_s: f64) -> (DVec3, DVec3, DVec3) {
        let f = (t_tdb_s - self.first_node_tdb_s) / 86_400.0;
        assert!((0.0..=1.0).contains(&f), "instant hors de la fenêtre");
        (
            hermite(&self.sun, f),
            hermite(&self.earth, f),
            hermite(&self.moon, f),
        )
    }
}

/// 2026-03-03 : nœuds 61 et 62 du fichier 2026 (00:00 TDB), soit 825768000.0 s après J2000.
pub const MARCH_3: Window = Window {
    first_node_tdb_s: 825768000.0,
    sun: [
        [
            -393998256.5267113,
            -762913445.7140625,
            -310666962.7034904,
            12.185259866102209,
            1.3160136670568738,
            0.30606595691357197,
        ],
        [
            -392945679.89125276,
            -762799033.9885107,
            -310640212.2610197,
            12.17993017316237,
            1.332400314168824,
            0.3131545341092984,
        ],
    ],
    earth: [
        [
            -141457183447.572,
            41165903088.36583,
            17865545362.77295,
            -9646.972544633782,
            -26092.14087937185,
            -11309.415698892399,
        ],
        [
            -142269331422.90012,
            38905326995.18215,
            16885717166.517921,
            -9152.358349957816,
            -26234.763357658347,
            -11371.26361097743,
        ],
    ],
    moon: [
        [
            -141805157466.33292,
            41307111104.33747,
            17928478540.51564,
            -10105.30057684078,
            -26903.84084517866,
            -11764.94728218622,
        ],
        [
            -142647304073.8837,
            38973263751.103325,
            16907965028.434671,
            -9386.47842306409,
            -27111.18692661461,
            -11853.14425557967,
        ],
    ],
};

/// 2026-08-12 : nœuds 223 et 224 du fichier 2026 (00:00 TDB), soit 839764800.0 s après J2000.
pub const AUGUST_12: Window = Window {
    first_node_tdb_s: 839764800.0,
    sun: [
        [
            -232327929.2021777,
            -727542916.1275954,
            -298940748.3640055,
            10.82654993741633,
            3.520832515234105,
            1.2805034042187189,
        ],
        [
            -231392822.3190136,
            -727238251.8454612,
            -298829907.0614584,
            10.81943893461431,
            3.531589504979591,
            1.285272533782918,
        ],
    ],
    earth: [
        [
            114113597125.3956,
            -92059709819.32985,
            -39890663208.28174,
            19097.450806700108,
            20522.42187761852,
            8896.945661512551,
        ],
        [
            115747186437.4499,
            -90273581845.40746,
            -39116332050.89723,
            18716.10322658172,
            20822.08999329125,
            9026.921287754414,
        ],
    ],
    moon: [
        [
            113884076599.5021,
            -91804259183.55109,
            -39767125966.235374,
            18243.53652183004,
            19958.37167969887,
            8552.09570900011,
        ],
        [
            115451583351.6655,
            -90074129185.38028,
            -39026043700.943535,
            18047.42856309675,
            20097.18754581223,
            8606.37417745062,
        ],
    ],
};

/// 2026-03-03 11:34:52 TDB (maximum de l'éclipse totale de Lune, NASA GSFC Espenak, carte LE2026Mar03T).
pub const LUNAR_ECLIPSE_MAX_TDB_S: f64 =
    MARCH_3.first_node_tdb_s + 11.0 * 3600.0 + 34.0 * 60.0 + 52.0;
/// 2026-08-12 17:47:05 TDB (maximum de l'éclipse totale de Soleil, NASA GSFC Espenak, tableau « Solar Eclipses 2021-2030 »).
pub const SOLAR_ECLIPSE_MAX_TDB_S: f64 =
    AUGUST_12.first_node_tdb_s + 17.0 * 3600.0 + 47.0 * 60.0 + 5.0;
