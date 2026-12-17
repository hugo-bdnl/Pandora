//! Corps ajoutés par E1.2 (lot 0c) : `data/bodies/subsystems.json` (`pandora-bodies-subsystems` v1, généré par
//! `tools/data/cli.py moons-bodies`), frère de `bodies.json` d'E1.1 et **non lu par `load`**.
//!
//! Contenu : 18 corps (Mars 499, planètes au corps, 12 lunes) avec GM, rayon, zonaux, ellipsoïde, figure des Galiléennes et
//! pôle IAU 2015 complet de `pck00011.tpc` ; par système, lunes repliées (GM, `a_f`, `ΔJ_n` figés sur les états du
//! 2026-01-01 00:00 TDB, condition `a_f <= 0,5 r_min`) et abandonnées ; blocs Terre, Mercure, Vénus (J2, `R_ref`, forme, pôle)
//! et Lune (pôle). Chaque grandeur porte une source de la table et son origine.
//!
//! Lot 3g (D136) : `orientations` (Soleil, Cérès, Pallas, Vesta : pôle et `W` seuls, sans zonal ni forme) complète les 22 pôles
//! déjà présents ; tout corps massif du produit a ainsi ses éléments de rotation. `systems[..].gm_included_moons` porte les lunes
//! comprises dans le GM d'une planète sans être repliées ni simulées (Phobos et Déimos pour Mars).

use pandora_model::{
    CategoryId, FileDigest, ObjectId, Provenance, Quantity, SourceId, SourceTable, StateVector,
    Unit,
};
use serde::Deserialize;

use crate::error::DataError;
use crate::root::{DataRoot, parse_json};
use crate::testmasses::FIRST_TESTMASS_OBJECT_ID;

pub const SUBSYSTEM_BODIES_PATH: &str = "data/bodies/subsystems.json";
const FORMAT: &str = "pandora-bodies-subsystems";
const VERSION: u32 = 1;
/// Tolérance relative des sommes de GM contrôlées au chargement : les sommes du fichier sont faites de gauche à droite en
/// binaire64, au plus 7 termes ; chaque addition arrondit de 0,5 ulp, soit au plus 3,5 `EPSILON` ; 8 `EPSILON` de marge.
const GM_SUM_TOLERANCE: f64 = 8.0 * f64::EPSILON;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Valued {
    value: f64,
    source: u32,
    origin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawZonal {
    r_ref_m: Option<Valued>,
    j2: Valued,
    j4: Option<Valued>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawShape {
    equatorial_m: Valued,
    polar_m: Valued,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFigure {
    r_s_m: Valued,
    j2_s: Valued,
    c22_s: Valued,
}

/// Angle de précession-nutation du système (degrés, degrés par siècle julien TDB, degrés par siècle²).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoleAngle {
    pub phase_deg: f64,
    pub rate_deg_per_cy: f64,
    pub accel_deg_per_cy2: f64,
}

/// Orientation IAU 2015 de `pck00011.tpc` : `alpha0 = a0 + a1 T + a2 T^2 + sum RA_j sin(theta_j)`, `delta0` avec `cos`,
/// `W = w0 + w1 d + w2 d^2 + sum PM_j sin(theta_j)` (`T` en siècles, `d` en jours TDB depuis J2000) ; les termes sont des
/// paires `[indice dans angles, amplitude en degrés]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pole {
    pub alpha0_deg_poly: [f64; 3],
    pub delta0_deg_poly: [f64; 3],
    pub angles: Vec<PoleAngle>,
    pub alpha_sin_terms_deg: Vec<(usize, f64)>,
    pub delta_cos_terms_deg: Vec<(usize, f64)>,
    pub pm_deg_poly: Option<[f64; 3]>,
    pub pm_sin_terms_deg: Vec<(usize, f64)>,
    pub source: u32,
    pub origin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBodyEntry {
    id: u64,
    name: String,
    category: String,
    horizons_id: String,
    system_barycentre_horizons_id: String,
    centre: String,
    gm_m3_per_s2: Valued,
    gm_display_m3_per_s2: Option<Valued>,
    radius_m: Valued,
    zonal: Option<RawZonal>,
    shape: Option<RawShape>,
    figure: Option<RawFigure>,
    pole: Pole,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOmitted {
    horizons_id: String,
    gm_m3_per_s2: Valued,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFolded {
    horizons_id: String,
    gm_m3_per_s2: Valued,
    w_minus_planet_m_and_m_per_s: [f64; 6],
    a_f_m: Valued,
    a_over_r_min: f64,
    in_delta_j: bool,
    delta_j2: Option<Valued>,
    delta_j4: Option<Valued>,
}

/// Lunes dont le GM est compris dans celui du système sans enregistrement `folded` ni corps simulé (Mars : 401 et 402).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIncludedMoons {
    horizons_ids: Vec<String>,
    source: u32,
    origin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSystemEntry {
    barycentre_horizons_id: String,
    name: String,
    centre: String,
    planet_horizons_id: String,
    member_horizons_ids: Vec<String>,
    folded: Vec<RawFolded>,
    omitted: Vec<RawOmitted>,
    planet_effective_gm_m3_per_s2: Valued,
    system_gm_m3_per_s2: Valued,
    system_gm_reference_m3_per_s2: Option<Valued>,
    folded_epoch_jd_tdb: Option<f64>,
    r_min_m: Option<Valued>,
    delta_j2: Option<Valued>,
    delta_j4: Option<Valued>,
    /// Absent : aucune lune comprise sans être repliée.
    #[serde(default)]
    gm_included_moons: Option<RawIncludedMoons>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExtra {
    horizons_id: String,
    name: String,
    r_ref_m: Option<Valued>,
    j2: Option<Valued>,
    j4: Option<Valued>,
    c20_normalized: Option<Valued>,
    shape: Option<RawShape>,
    pole: Pole,
}

/// Corps dont le fichier ne porte que le pôle et `W` (lot 3g) : Soleil, Cérès, Pallas, Vesta.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOrientation {
    horizons_id: String,
    name: String,
    pole: Pole,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConstants {
    au_m: f64,
    emrat: f64,
    denum: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBodies {
    format: String,
    version: u32,
    note: String,
    extracted_utc: String,
    pck_extracted_utc: String,
    gm_source_url: String,
    pck_source_url: String,
    constants: RawConstants,
    systems: Vec<RawSystemEntry>,
    earth: RawExtra,
    mercury: RawExtra,
    venus: RawExtra,
    moon: RawExtra,
    orientations: Vec<RawOrientation>,
    bodies: Vec<RawBodyEntry>,
}

/// Zonaux non normalisés d'une planète (avec le rayon de référence de la même éphéméride).
#[derive(Debug, Clone, PartialEq)]
pub struct Zonal {
    /// `None` pour Pluton (J2 = 0, sans rayon de référence).
    pub r_ref_m: Option<Quantity>,
    pub j2: Quantity,
    pub j4: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoonBodyRecord {
    pub id: ObjectId,
    pub name: String,
    pub category: CategoryId,
    pub horizons_id: String,
    pub system_barycentre_horizons_id: String,
    pub gm_m3_per_s2: Quantity,
    /// GM d'affichage (Mars, MAR099) quand il diffère du GM dynamique.
    pub gm_display_m3_per_s2: Option<Quantity>,
    pub radius_m: Quantity,
    pub zonal: Option<Zonal>,
    /// Figure propre d'une Galiléenne `(R_s, J2_s, C22_s)`.
    pub figure: Option<(Quantity, Quantity, Quantity)>,
    /// Ellipsoïde de révolution `(équatorial, polaire)`.
    pub equatorial_polar_m: Option<(Quantity, Quantity)>,
    pub pole: Pole,
}

/// Lune repliée dans la planète effective, avec ses constantes figées au 2026-01-01.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldedRecord {
    pub horizons_id: String,
    pub gm_m3_per_s2: Quantity,
    /// `w_f - w_P` (m, m/s) de `500@b` au JD 2461041,5, pour recalculer `a_f`.
    pub w_minus_planet: StateVector,
    pub a_f_m: Quantity,
    /// `a_f <= 0,5 r_min` : la lune entre dans `ΔJ_n`.
    pub in_delta_j: bool,
    pub delta_j2: Option<Quantity>,
    pub delta_j4: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemRecord {
    pub barycentre_horizons_id: String,
    pub name: String,
    pub planet_horizons_id: String,
    pub member_horizons_ids: Vec<String>,
    pub folded: Vec<FoldedRecord>,
    /// Lunes abandonnées (GM pour les lunes omises, hors de `system_gm`).
    pub omitted_gm: Vec<(String, Quantity)>,
    pub planet_effective_gm_m3_per_s2: Quantity,
    pub system_gm_m3_per_s2: Quantity,
    /// Distance du membre le plus proche à l'époque figée (systèmes à repliées).
    pub r_min_m: Option<Quantity>,
    /// `ΔJ2`, `ΔJ4` du système (somme des repliées retenues ; 0 si aucune).
    pub delta_j2: Option<Quantity>,
    pub delta_j4: Option<Quantity>,
    /// Numéros Horizons des lunes comprises dans le GM de la planète sans être repliées ni simulées (Mars : 401, 402) ; vide
    /// sinon. Source du GM : celle de `planet_effective_gm_m3_per_s2`.
    pub gm_included_moon_horizons_ids: Vec<String>,
}

/// Planète d'E1.1 ou Lune dont E1.2 ajoute des données (Terre 399, Mercure 199, Vénus 299, Lune 301).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtraBody {
    pub horizons_id: String,
    pub name: String,
    pub r_ref_m: Option<Quantity>,
    pub j2: Option<Quantity>,
    pub j4: Option<Quantity>,
    pub equatorial_polar_m: Option<(Quantity, Quantity)>,
    pub pole: Pole,
}

/// Corps dont le fichier ne porte que l'orientation (Soleil `10`, Cérès `1;`, Pallas `2;`, Vesta `4;` : les `horizons_id` de
/// `bodies.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct OrientationBody {
    pub horizons_id: String,
    pub name: String,
    pub pole: Pole,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubsystemBodies {
    pub bodies: Vec<MoonBodyRecord>,
    pub systems: Vec<SystemRecord>,
    /// Terre, Mercure, Vénus, Lune, dans cet ordre.
    pub extras: Vec<ExtraBody>,
    /// Soleil, Cérès, Pallas, Vesta : orientation seule (lot 3g).
    pub orientations: Vec<OrientationBody>,
    pub digest: FileDigest,
}

impl SubsystemBodies {
    /// Le pôle de chaque corps du fichier qui en porte un, par numéro Horizons de l'objet : les 18 corps de `bodies`, les
    /// `extras` (Terre, Mercure, Vénus, Lune) et les `orientations`. Un seul pôle par corps (identifiants uniques à la charge).
    pub fn poles(&self) -> Vec<(&str, &Pole)> {
        let mut out: Vec<(&str, &Pole)> = Vec::with_capacity(26);
        out.extend(
            self.bodies
                .iter()
                .map(|b| (b.horizons_id.as_str(), &b.pole)),
        );
        out.extend(
            self.extras
                .iter()
                .map(|e| (e.horizons_id.as_str(), &e.pole)),
        );
        out.extend(
            self.orientations
                .iter()
                .map(|o| (o.horizons_id.as_str(), &o.pole)),
        );
        out
    }
}

type Loaded<T> = Result<T, DataError>;

fn schema<T>(message: impl Into<String>) -> Loaded<T> {
    Err(DataError::schema(SUBSYSTEM_BODIES_PATH, message))
}

/// `signed = true` : un zonal (J2, J4) peut être négatif ou nul ; sinon la valeur doit être > 0.
fn quantity(
    v: &Valued,
    unit: Unit,
    what: &str,
    signed: bool,
    sources: &SourceTable,
) -> Loaded<Quantity> {
    let value_ok = v.value.is_finite() && (signed || v.value > 0.0);
    if !value_ok || v.origin.trim().is_empty() {
        return schema(format!(
            "{what} : valeur {} invalide ou origine vide",
            v.value
        ));
    }
    let source = SourceId(v.source);
    if sources.get(source).is_none() {
        return Err(DataError::MissingSource {
            path: SUBSYSTEM_BODIES_PATH.to_owned(),
        });
    }
    Ok(Quantity {
        value_si: v.value,
        unit,
        provenance: Provenance::Real { source },
    })
}

fn optional(
    v: &Option<Valued>,
    unit: Unit,
    what: &str,
    signed: bool,
    sources: &SourceTable,
) -> Loaded<Option<Quantity>> {
    v.as_ref()
        .map(|v| quantity(v, unit, what, signed, sources))
        .transpose()
}

/// Pôle complet : source de la table, termes dans la table d'angles, polynômes finis et `W` (`pm_deg_poly`) PRÉSENT et fini
/// (lot 3g : le méridien origine oriente le rendu ; un `W` absent ou non fini ne doit pas passer pour l'identité).
fn pole_ok(p: &Pole, sources: &SourceTable) -> bool {
    sources.get(SourceId(p.source)).is_some() && pole_complete(p)
}

/// [`pole_ok`] sans la table de sources : origine non vide, termes dans la table d'angles, valeurs finies, `W` présent.
fn pole_complete(p: &Pole) -> bool {
    let n = p.angles.len();
    !p.origin.is_empty()
        && p.alpha_sin_terms_deg
            .iter()
            .chain(&p.delta_cos_terms_deg)
            .chain(&p.pm_sin_terms_deg)
            .all(|t| t.0 < n && t.1.is_finite())
        && p.alpha0_deg_poly
            .iter()
            .chain(&p.delta0_deg_poly)
            .all(|v| v.is_finite())
        && p.angles.iter().all(|a| {
            a.phase_deg.is_finite()
                && a.rate_deg_per_cy.is_finite()
                && a.accel_deg_per_cy2.is_finite()
        })
        && p.pm_deg_poly
            .is_some_and(|w| w.iter().all(|v| v.is_finite()))
}

/// Ellipsoïde `(équatorial, polaire)` : refuse un rayon équatorial inférieur au polaire (aplatissement négatif).
fn shape(
    s: &Option<RawShape>,
    what: &str,
    sources: &SourceTable,
) -> Loaded<Option<(Quantity, Quantity)>> {
    let Some(s) = s else { return Ok(None) };
    let eq = quantity(&s.equatorial_m, Unit::M, what, false, sources)?;
    let po = quantity(&s.polar_m, Unit::M, what, false, sources)?;
    if eq.value_si < po.value_si {
        return schema(format!(
            "{what} : rayon équatorial {} < polaire {}",
            eq.value_si, po.value_si
        ));
    }
    Ok(Some((eq, po)))
}

fn body(e: RawBodyEntry, sources: &SourceTable) -> Loaded<MoonBodyRecord> {
    let what = |q: &str| format!("{} {q}", e.name);
    let zonal = match &e.zonal {
        None => None,
        Some(z) => Some(Zonal {
            r_ref_m: optional(&z.r_ref_m, Unit::M, &what("R_ref"), false, sources)?,
            j2: quantity(&z.j2, Unit::Dimensionless, &what("J2"), true, sources)?,
            j4: optional(&z.j4, Unit::Dimensionless, &what("J4"), true, sources)?,
        }),
    };
    let figure = match &e.figure {
        None => None,
        Some(f) => Some((
            quantity(&f.r_s_m, Unit::M, &what("R_s"), false, sources)?,
            quantity(&f.j2_s, Unit::Dimensionless, &what("J2_s"), false, sources)?,
            quantity(
                &f.c22_s,
                Unit::Dimensionless,
                &what("C22_s"),
                false,
                sources,
            )?,
        )),
    };
    Ok(MoonBodyRecord {
        id: ObjectId(e.id),
        category: CategoryId::new(&e.category),
        gm_m3_per_s2: quantity(&e.gm_m3_per_s2, Unit::M3PerS2, &what("gm"), false, sources)?,
        gm_display_m3_per_s2: optional(
            &e.gm_display_m3_per_s2,
            Unit::M3PerS2,
            &what("gm affiché"),
            false,
            sources,
        )?,
        radius_m: quantity(&e.radius_m, Unit::M, &what("rayon"), false, sources)?,
        equatorial_polar_m: shape(&e.shape, &what("ellipsoïde"), sources)?,
        zonal,
        figure,
        name: e.name,
        horizons_id: e.horizons_id,
        system_barycentre_horizons_id: e.system_barycentre_horizons_id,
        pole: e.pole,
    })
}

fn extra(e: RawExtra, expected_id: &str, sources: &SourceTable) -> Loaded<ExtraBody> {
    if e.horizons_id != expected_id || e.name.is_empty() || !pole_ok(&e.pole, sources) {
        return schema(format!(
            "{} : identifiant {} (attendu {expected_id}) ou pôle invalide",
            e.name, e.horizons_id
        ));
    }
    if let Some(c20) = &e.c20_normalized {
        quantity(c20, Unit::Dimensionless, "C20 normalisé", true, sources)?;
    }
    Ok(ExtraBody {
        r_ref_m: optional(
            &e.r_ref_m,
            Unit::M,
            &format!("{} R_ref", e.name),
            false,
            sources,
        )?,
        j2: optional(
            &e.j2,
            Unit::Dimensionless,
            &format!("{} J2", e.name),
            true,
            sources,
        )?,
        j4: optional(
            &e.j4,
            Unit::Dimensionless,
            &format!("{} J4", e.name),
            true,
            sources,
        )?,
        equatorial_polar_m: shape(&e.shape, &format!("{} ellipsoïde", e.name), sources)?,
        horizons_id: e.horizons_id,
        name: e.name,
        pole: e.pole,
    })
}

fn folded(f: &RawFolded, sources: &SourceTable) -> Loaded<FoldedRecord> {
    let w = f.w_minus_planet_m_and_m_per_s;
    let w_ok = w.iter().all(|v| v.is_finite()) && f.a_over_r_min.is_finite();
    if !w_ok || (f.in_delta_j != f.delta_j2.is_some()) || (f.in_delta_j != f.delta_j4.is_some()) {
        return schema(format!(
            "repliée {} : état relatif, rapport a_f/r_min ou ΔJ_n incohérent avec in_delta_j",
            f.horizons_id
        ));
    }
    let what = |q: &str| format!("{} {q}", f.horizons_id);
    Ok(FoldedRecord {
        horizons_id: f.horizons_id.clone(),
        gm_m3_per_s2: quantity(&f.gm_m3_per_s2, Unit::M3PerS2, &what("gm"), false, sources)?,
        w_minus_planet: StateVector {
            position_m: [w[0], w[1], w[2]],
            velocity_m_per_s: [w[3], w[4], w[5]],
        },
        a_f_m: quantity(&f.a_f_m, Unit::M, &what("a_f"), false, sources)?,
        in_delta_j: f.in_delta_j,
        delta_j2: optional(
            &f.delta_j2,
            Unit::Dimensionless,
            &what("ΔJ2"),
            true,
            sources,
        )?,
        delta_j4: optional(
            &f.delta_j4,
            Unit::Dimensionless,
            &what("ΔJ4"),
            true,
            sources,
        )?,
    })
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= GM_SUM_TOLERANCE * a.abs().max(b.abs())
}

fn system(
    s: &RawSystemEntry,
    bodies: &[MoonBodyRecord],
    sources: &SourceTable,
) -> Loaded<SystemRecord> {
    let id = &s.barycentre_horizons_id;
    if s.centre != format!("500@{id}") || s.name.is_empty() {
        return schema(format!("système {id} : centre invalide"));
    }
    let find = |hid: &String| bodies.iter().find(|b| &b.horizons_id == hid);
    let Some(planet) = find(&s.planet_horizons_id) else {
        return schema(format!(
            "système {id} : planète {} absente de bodies",
            s.planet_horizons_id
        ));
    };
    let mut members_gm = Vec::with_capacity(s.member_horizons_ids.len());
    for m in &s.member_horizons_ids {
        match find(m) {
            Some(b) => members_gm.push(b.gm_m3_per_s2.value_si),
            None => return schema(format!("système {id} : membre {m} absent de bodies")),
        }
    }
    let folded_records = s
        .folded
        .iter()
        .map(|f| folded(f, sources))
        .collect::<Loaded<Vec<_>>>()?;
    let mut effective = planet.gm_m3_per_s2.value_si;
    for f in &folded_records {
        effective += f.gm_m3_per_s2.value_si;
    }
    let mut total = s.planet_effective_gm_m3_per_s2.value;
    for g in members_gm {
        total += g;
    }
    if !near(s.planet_effective_gm_m3_per_s2.value, effective)
        || !near(s.system_gm_m3_per_s2.value, total)
    {
        return schema(format!(
            "système {id} : GM de la planète effective ({}) ou du système ({}) différent de la somme des GM \
             ({effective}, {total})",
            s.planet_effective_gm_m3_per_s2.value, s.system_gm_m3_per_s2.value
        ));
    }
    if let Some(r) = &s.system_gm_reference_m3_per_s2 {
        quantity(
            r,
            Unit::M3PerS2,
            "gm de référence du système",
            false,
            sources,
        )?;
    }
    if s.folded.is_empty() != s.folded_epoch_jd_tdb.is_none()
        || s.folded.is_empty() != s.delta_j2.is_none()
        || s.folded.is_empty() != s.r_min_m.is_none()
    {
        return schema(format!(
            "système {id} : constantes des repliées incomplètes"
        ));
    }
    let included = match &s.gm_included_moons {
        None => Vec::new(),
        Some(m) => {
            let distinct = m
                .horizons_ids
                .iter()
                .enumerate()
                .all(|(i, h)| !h.is_empty() && !m.horizons_ids[..i].contains(h));
            let overlaps = m.horizons_ids.iter().any(|h| {
                s.member_horizons_ids.contains(h) || s.folded.iter().any(|f| &f.horizons_id == h)
            });
            if m.horizons_ids.is_empty()
                || !distinct
                || overlaps
                || m.origin.trim().is_empty()
                || sources.get(SourceId(m.source)).is_none()
            {
                return schema(format!(
                    "système {id} : lunes comprises dans le GM vides, en double, déjà membres ou repliées, ou sans source"
                ));
            }
            m.horizons_ids.clone()
        }
    };
    let omitted = s
        .omitted
        .iter()
        .map(|l| {
            Ok((
                l.horizons_id.clone(),
                quantity(
                    &l.gm_m3_per_s2,
                    Unit::M3PerS2,
                    &l.horizons_id,
                    false,
                    sources,
                )?,
            ))
        })
        .collect::<Loaded<Vec<_>>>()?;
    Ok(SystemRecord {
        barycentre_horizons_id: id.clone(),
        name: s.name.clone(),
        planet_horizons_id: s.planet_horizons_id.clone(),
        member_horizons_ids: s.member_horizons_ids.clone(),
        gm_included_moon_horizons_ids: included,
        folded: folded_records,
        omitted_gm: omitted,
        planet_effective_gm_m3_per_s2: quantity(
            &s.planet_effective_gm_m3_per_s2,
            Unit::M3PerS2,
            "gm planète effective",
            false,
            sources,
        )?,
        system_gm_m3_per_s2: quantity(
            &s.system_gm_m3_per_s2,
            Unit::M3PerS2,
            "gm système",
            false,
            sources,
        )?,
        r_min_m: optional(&s.r_min_m, Unit::M, "r_min", false, sources)?,
        delta_j2: optional(
            &s.delta_j2,
            Unit::Dimensionless,
            "ΔJ2 du système",
            true,
            sources,
        )?,
        delta_j4: optional(
            &s.delta_j4,
            Unit::Dimensionless,
            "ΔJ4 du système",
            true,
            sources,
        )?,
    })
}

/// Les pôles (numéro Horizons de l'objet, éléments de rotation complets) d'un `subsystems.json` en mémoire, dans l'ordre de
/// [`SubsystemBodies::poles`] : sans table de sources ni empreinte. Pour les outils qui embarquent le fichier (scène de mesure du
/// lab) ; le produit passe par [`load_subsystem_bodies`].
///
/// # Errors
/// JSON invalide, format ou version inattendus, pôle incomplet (`W` absent ou non fini, terme sans angle).
pub fn poles_from_json(bytes: &[u8]) -> Loaded<Vec<(String, Pole)>> {
    let file: RawBodies = parse_json(SUBSYSTEM_BODIES_PATH, bytes)?;
    if file.format != FORMAT || file.version != VERSION {
        return schema("format ou version inattendus");
    }
    let mut out: Vec<(String, Pole)> = Vec::new();
    let all = file
        .bodies
        .into_iter()
        .map(|b| (b.horizons_id, b.pole))
        .chain([file.earth, file.mercury, file.venus, file.moon].map(|e| (e.horizons_id, e.pole)))
        .chain(
            file.orientations
                .into_iter()
                .map(|o| (o.horizons_id, o.pole)),
        );
    for (horizons_id, pole) in all {
        if horizons_id.is_empty()
            || !pole_complete(&pole)
            || out.iter().any(|(h, _)| *h == horizons_id)
        {
            return schema(format!(
                "pôle de « {horizons_id} » : identifiant vide ou en double, ou éléments incomplets"
            ));
        }
        out.push((horizons_id, pole));
    }
    Ok(out)
}

/// Charge `data/bodies/subsystems.json` : format, version, identifiants uniques (< `FIRST_TESTMASS_OBJECT_ID`), GM et
/// rayons > 0, ellipsoïdes `équatorial >= polaire`, une source de la table pour chaque grandeur et chaque pôle, planète et
/// membres de chaque système présents dans `bodies`, GM de la planète effective et du système égaux aux sommes des GM.
pub fn load_subsystem_bodies(root: &DataRoot, sources: &SourceTable) -> Loaded<SubsystemBodies> {
    let (bytes, digest) = root.read(SUBSYSTEM_BODIES_PATH)?;
    let file: RawBodies = parse_json(SUBSYSTEM_BODIES_PATH, &bytes)?;
    let meta_ok = file.format == FORMAT
        && file.version == VERSION
        && !file.note.is_empty()
        && crate::sources::is_iso_date(&file.extracted_utc)
        && crate::sources::is_iso_date(&file.pck_extracted_utc)
        && !file.gm_source_url.is_empty()
        && !file.pck_source_url.is_empty()
        && file.constants.au_m > 0.0
        && file.constants.emrat > 0.0
        && file.constants.denum > 0.0;
    if !meta_ok || file.bodies.is_empty() {
        return schema("métadonnées incomplètes ou liste vide");
    }
    let mut bodies: Vec<MoonBodyRecord> = Vec::with_capacity(file.bodies.len());
    for e in file.bodies {
        if e.id >= FIRST_TESTMASS_OBJECT_ID
            || e.name.is_empty()
            || e.horizons_id.is_empty()
            || e.centre != format!("500@{}", e.system_barycentre_horizons_id)
            || bodies
                .iter()
                .any(|b| b.id.0 == e.id || b.horizons_id == e.horizons_id)
            || !pole_ok(&e.pole, sources)
        {
            return schema(format!(
                "corps « {} » : identifiant, centre ou pôle invalide",
                e.name
            ));
        }
        bodies.push(body(e, sources)?);
    }
    let systems = file
        .systems
        .iter()
        .map(|s| system(s, &bodies, sources))
        .collect::<Loaded<Vec<_>>>()?;
    let extras = vec![
        extra(file.earth, "399", sources)?,
        extra(file.mercury, "199", sources)?,
        extra(file.venus, "299", sources)?,
        extra(file.moon, "301", sources)?,
    ];
    let mut orientations: Vec<OrientationBody> = Vec::with_capacity(file.orientations.len());
    for o in file.orientations {
        let known = |h: &str| {
            bodies.iter().any(|b| b.horizons_id == h)
                || extras.iter().any(|e| e.horizons_id == h)
                || orientations.iter().any(|p| p.horizons_id == h)
        };
        if o.horizons_id.is_empty()
            || o.name.is_empty()
            || known(&o.horizons_id)
            || !pole_ok(&o.pole, sources)
        {
            return schema(format!(
                "orientation « {} » ({}) : identifiant vide ou en double, ou pôle invalide",
                o.name, o.horizons_id
            ));
        }
        orientations.push(OrientationBody {
            horizons_id: o.horizons_id,
            name: o.name,
            pole: o.pole,
        });
    }
    Ok(SubsystemBodies {
        bodies,
        systems,
        extras,
        orientations,
        digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::root::test_support::root_with;
    use crate::sources::{SOURCES_PATH, load_sources};
    use serde_json::{Value, json};

    const SOURCES: &str = r#"[{"id":1,"key":"k","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"}]"#;

    fn q(v: f64) -> Value {
        json!({"value": v, "source": 1, "origin": "o"})
    }

    fn pole() -> Value {
        json!({"alpha0_deg_poly":[1.0,0.0,0.0],"delta0_deg_poly":[2.0,0.0,0.0],"angles":[],"alpha_sin_terms_deg":[],
            "delta_cos_terms_deg":[],"pm_deg_poly":[3.0,4.0,0.0],"pm_sin_terms_deg":[],"source":1,"origin":"o"})
    }

    fn body_entry(id: u64, name: &str, hid: &str, gm: f64) -> Value {
        json!({"id":id,"name":name,"category":"moon","horizons_id":hid,"system_barycentre_horizons_id":"5","centre":"500@5",
            "gm_m3_per_s2":q(gm),"radius_m":q(1.0e6),"zonal":null,"shape":null,"figure":null,"pole":pole()})
    }

    fn extra_entry(hid: &str) -> Value {
        json!({"horizons_id":hid,"name":"X","r_ref_m":null,"j2":null,"j4":null,"c20_normalized":null,"shape":null,"pole":pole()})
    }

    /// Fichier valide minimal : système 5 (planète 599, membre 501, repliée 505).
    fn valid() -> Value {
        let folded = json!({"horizons_id":"505","gm_m3_per_s2":q(1.0e8),"w_minus_planet_m_and_m_per_s":[1.0,2.0,3.0,4.0,5.0,6.0],
            "a_f_m":q(1.8e8),"a_over_r_min":0.43,"in_delta_j":true,"delta_j2":q(4.2e-9),"delta_j4":q(-2.0e-8)});
        json!({"format":"pandora-bodies-subsystems","version":1,"note":"n","extracted_utc":"2026-11-25",
            "pck_extracted_utc":"2026-11-25","gm_source_url":"u","pck_source_url":"u",
            "constants":{"au_m":1.0,"emrat":1.0,"denum":440.0},
            "systems":[{"barycentre_horizons_id":"5","name":"Jupiter","centre":"500@5","planet_horizons_id":"599",
                "member_horizons_ids":["501"],"folded":[folded],"omitted":[],
                "planet_effective_gm_m3_per_s2":q(1.0e17 + 1.0e8),"system_gm_m3_per_s2":q(1.0e17 + 1.0e8 + 5.0e12),
                "folded_epoch_jd_tdb":2461041.5,"r_min_m":q(4.2e8),"delta_j2":q(4.2e-9),"delta_j4":q(-2.0e-8)}],
            "earth":extra_entry("399"),"mercury":extra_entry("199"),"venus":extra_entry("299"),"moon":extra_entry("301"),
            "orientations":[{"horizons_id":"10","name":"Sun","pole":pole()}],
            "bodies":[body_entry(6,"Jupiter","599",1.0e17),body_entry(14,"Io","501",5.0e12)]})
    }

    fn load(name: &str, doc: &Value) -> Loaded<SubsystemBodies> {
        let text = serde_json::to_string(doc).unwrap();
        let root = root_with(
            name,
            &[(SOURCES_PATH, SOURCES), (SUBSYSTEM_BODIES_PATH, &text)],
        );
        let (sources, _) = load_sources(&root).unwrap();
        load_subsystem_bodies(&root, &sources)
    }

    fn refused(name: &str, doc: &Value) {
        let r = load(name, doc);
        assert!(matches!(r, Err(DataError::Schema { .. })), "{name} : {r:?}");
    }

    #[test]
    fn a_valid_file_loads_with_fold_constants_and_extras() {
        let l = load("sb-ok", &valid()).unwrap();
        assert_eq!(l.bodies.len(), 2);
        assert_eq!(l.extras.len(), 4);
        let s = &l.systems[0];
        assert!(s.folded[0].in_delta_j);
        assert_eq!(s.folded[0].w_minus_planet.velocity_m_per_s, [4.0, 5.0, 6.0]);
        assert_eq!(s.delta_j2.as_ref().unwrap().value_si, 4.2e-9);
        assert_eq!(l.bodies[1].gm_m3_per_s2.unit, Unit::M3PerS2);
    }

    #[test]
    fn a_member_or_planet_absent_from_bodies_is_refused() {
        let mut d = valid();
        d["systems"][0]["member_horizons_ids"] = json!(["501", "502"]);
        refused("sb-member", &d);
        let mut d = valid();
        d["systems"][0]["planet_horizons_id"] = json!("699");
        refused("sb-planet", &d);
    }

    #[test]
    fn an_effective_planet_gm_that_is_not_planet_plus_folded_is_refused() {
        let mut d = valid();
        d["systems"][0]["planet_effective_gm_m3_per_s2"] = q(1.0e17 + 1.0e8 + 1.0e3);
        refused("sb-effective", &d);
        let mut d = valid();
        d["systems"][0]["system_gm_m3_per_s2"] = q(2.0e17);
        refused("sb-system", &d);
    }

    #[test]
    fn an_equatorial_radius_below_the_polar_one_is_refused() {
        let mut d = valid();
        d["bodies"][0]["shape"] = json!({"equatorial_m": q(6.0e7), "polar_m": q(7.0e7)});
        refused("sb-shape", &d);
        let mut d = valid();
        d["bodies"][0]["shape"] = json!({"equatorial_m": q(7.0e7), "polar_m": q(6.0e7)});
        assert!(load("sb-shape-ok", &d).is_ok());
    }

    #[test]
    fn a_pole_term_without_angle_and_inconsistent_fold_flags_are_refused() {
        let mut d = valid();
        d["bodies"][0]["pole"]["alpha_sin_terms_deg"] = json!([[0, 0.1]]);
        refused("sb-pole", &d);
        let mut d = valid();
        d["systems"][0]["folded"][0]["delta_j2"] = Value::Null;
        refused("sb-flag", &d);
        let mut d = valid();
        d["systems"][0]["folded_epoch_jd_tdb"] = Value::Null;
        refused("sb-epoch", &d);
    }

    #[test]
    fn duplicate_ids_a_wrong_extra_and_a_missing_source_are_refused() {
        let mut d = valid();
        d["bodies"][1]["id"] = json!(6);
        refused("sb-dup", &d);
        let mut d = valid();
        d["venus"]["horizons_id"] = json!("399");
        refused("sb-extra", &d);
        let mut d = valid();
        d["bodies"][0]["gm_m3_per_s2"]["source"] = json!(9);
        let r = load("sb-src", &d);
        assert!(matches!(r, Err(DataError::MissingSource { .. })), "{r:?}");
    }

    #[test]
    fn a_pole_needs_a_present_and_finite_prime_meridian() {
        // Lot 3g : `W` oriente le rendu ; `null`, valeur non finie ou terme sans angle : fichier refusé, jamais l'identité.
        for (name, edit) in [
            ("sb-w-null", Value::Null),
            ("sb-w-nan", json!([f64::MAX * 2.0, 0.0, 0.0])),
        ] {
            let mut d = valid();
            d["bodies"][0]["pole"]["pm_deg_poly"] = edit.clone();
            refused(name, &d);
            let mut d = valid();
            d["earth"]["pole"]["pm_deg_poly"] = edit.clone();
            refused(&format!("{name}-extra"), &d);
            let mut d = valid();
            d["orientations"][0]["pole"]["pm_deg_poly"] = edit;
            refused(&format!("{name}-orientation"), &d);
        }
        let mut d = valid();
        d["bodies"][0]["pole"]["pm_sin_terms_deg"] = json!([[0, 0.1]]);
        refused("sb-w-term", &d);
    }

    #[test]
    fn orientation_only_bodies_load_and_are_listed_with_every_other_pole() {
        let l = load("sb-orient", &valid()).unwrap();
        assert_eq!(l.orientations.len(), 1);
        assert_eq!(l.orientations[0].horizons_id, "10");
        assert_eq!(l.orientations[0].pole.pm_deg_poly, Some([3.0, 4.0, 0.0]));
        let ids: Vec<&str> = l.poles().iter().map(|(h, _)| *h).collect();
        assert_eq!(ids, ["599", "501", "399", "199", "299", "301", "10"]);
        let mut d = valid();
        d["orientations"][0]["horizons_id"] = json!("501");
        refused("sb-orient-dup", &d);
        let mut d = valid();
        d["orientations"] = json!([d["orientations"][0].clone(), d["orientations"][0].clone()]);
        refused("sb-orient-dup2", &d);
        let mut d = valid();
        d["orientations"][0]["pole"]["source"] = json!(9);
        refused("sb-orient-src", &d);
        let mut d = valid();
        d.as_object_mut().unwrap().remove("orientations");
        refused("sb-orient-missing", &d);
    }

    #[test]
    fn the_moons_included_in_a_planet_gm_are_data_and_are_checked() {
        let mut d = valid();
        assert!(
            load("sb-inc-none", &d).unwrap().systems[0]
                .gm_included_moon_horizons_ids
                .is_empty()
        );
        d["systems"][0]["gm_included_moons"] =
            json!({"horizons_ids": ["401", "402"], "source": 1, "origin": "o"});
        let l = load("sb-inc", &d).unwrap();
        assert_eq!(l.systems[0].gm_included_moon_horizons_ids, ["401", "402"]);
        for (name, edit) in [
            (
                "sb-inc-empty",
                json!({"horizons_ids": [], "source": 1, "origin": "o"}),
            ),
            (
                "sb-inc-dup",
                json!({"horizons_ids": ["401", "401"], "source": 1, "origin": "o"}),
            ),
            (
                "sb-inc-member",
                json!({"horizons_ids": ["501"], "source": 1, "origin": "o"}),
            ),
            (
                "sb-inc-folded",
                json!({"horizons_ids": ["505"], "source": 1, "origin": "o"}),
            ),
            (
                "sb-inc-origin",
                json!({"horizons_ids": ["401"], "source": 1, "origin": " "}),
            ),
            (
                "sb-inc-source",
                json!({"horizons_ids": ["401"], "source": 9, "origin": "o"}),
            ),
        ] {
            let mut d = valid();
            d["systems"][0]["gm_included_moons"] = edit;
            refused(name, &d);
        }
    }

    #[test]
    fn poles_from_json_lists_every_pole_without_a_source_table() {
        let text = serde_json::to_string(&valid()).unwrap();
        let poles = poles_from_json(text.as_bytes()).unwrap();
        let ids: Vec<&str> = poles.iter().map(|(h, _)| h.as_str()).collect();
        assert_eq!(ids, ["599", "501", "399", "199", "299", "301", "10"]);
        let mut d = valid();
        d["orientations"][0]["pole"]["pm_deg_poly"] = Value::Null;
        let text = serde_json::to_string(&d).unwrap();
        assert!(poles_from_json(text.as_bytes()).is_err());
        let mut d = valid();
        d["version"] = json!(2);
        assert!(poles_from_json(serde_json::to_string(&d).unwrap().as_bytes()).is_err());
    }
}
