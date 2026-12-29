//! La trajectoire d'un visiteur sélectionné, et la vue de son passage (D199). La ligne est l'hyperbole lue sur l'état
//! courant autour de son centre (`pandora_sim::hyperbola`, les fonctions de la pose) : elle passe par le visiteur
//! affiché. La vue la regarde de face, en orbite autour du centre.

use std::sync::Arc;

use pandora_content::events::spawn::Trajectory;
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_events::{EventLog, is_real_visitor};
use pandora_model::{ObjectId, Provenance, Selection};
use pandora_navigation::{CameraRig, ECLIPTIC_NORTH_ICRF};
use pandora_scenario::ViewState;
use pandora_sim::hyperbola::{Arrival, arrival_state, read_arrival};
use pandora_world::HostHandle;

use crate::creator_preview::{OrbitPreview, PreviewCentre};
use crate::preview_bridge::gm_of;
use crate::product_camera::restored_rig;
use crate::visitor_eval::{centre_of, instants};

const AU_M: f64 = 149_597_870_700.0;
/// Demi-hauteur du champ au niveau du centre, en distances minimales : la courbure tient à l'écran et le visiteur au
/// passage reste à un tiers de la demi-hauteur sous le centre, hors des panneaux (convention d'affichage).
const VIEW_PERIAPSIDES: f64 = 3.0;
/// Et jamais moins que cela : un passage rasant ne colle pas la caméra à l'étoile.
const VIEW_MIN_HALF_HEIGHT_M: f64 = 0.5 * AU_M;
/// Écart des éléments (relatif, ou rad) au-delà duquel la ligne est retracée ; en deçà, à ce cadrage, rien ne bouge.
const SAME_ELEMENTS: f64 = 1.0e-6;
/// Numéros de géométrie distincts de ceux de l'aperçu du créateur.
const REVISION_BASE: u64 = 1 << 63;

/// L'hyperbole d'un visiteur à une date.
struct Orbit {
    centre: PreviewCentre,
    centre_position: UniversePos,
    gm_m3_per_s2: f64,
    arrival: Arrival,
    /// Visiteur, relatif au centre.
    body_m: DVec3,
    normal: DVec3,
    radius_m: f64,
}

/// Le centre autour duquel `id` est un visiteur : le primaire de sa région pour un réel, celui de sa création pour un
/// inventé ; `None` pour tout autre corps, ou sans primaire.
fn centre_body(host: &HostHandle, log: &EventLog, id: ObjectId) -> Option<PreviewCentre> {
    let objects = host.objects();
    let object = objects.get(id)?;
    if is_real_visitor(object) {
        let regions = host.regions();
        let region = regions.iter().find(|r| r.id == object.region)?;
        return region.primary.map(PreviewCentre::Body);
    }
    let Provenance::Created { event } = object.provenance else {
        return None;
    };
    let payload = &log.get(event)?.payload;
    match serde_json::from_value(payload.get("trajectory")?.clone()) {
        Ok(Trajectory::Visitor(path)) => Some(match centre_of(path.center) {
            (a, None) => PreviewCentre::Body(a),
            (a, Some(b)) => PreviewCentre::Pair(a, b),
        }),
        _ => None,
    }
}

/// `None` : pas un visiteur, centre absent, ou orbite devenue liée.
fn orbit_of(host: &HostHandle, log: &EventLog, id: ObjectId, t_tdb_s: f64) -> Option<Orbit> {
    let centre = centre_body(host, log, id)?;
    let objects = host.objects();
    let at = |body: ObjectId| {
        let gm = objects.get(body).and_then(gm_of)?;
        Some((host.state_of(body, t_tdb_s)?.0, gm))
    };
    let (position, local_m, velocity, gm) = match centre {
        PreviewCentre::Body(a) => {
            let (s, gm) = at(a)?;
            (s.position, s.local.position_m, s.local.velocity_m_per_s, gm)
        }
        PreviewCentre::Pair(a, b) => {
            let ((sa, ga), (sb, gb)) = (at(a)?, at(b)?);
            let share = gb / (ga + gb);
            let mix =
                |x: [f64; 3], y: [f64; 3]| std::array::from_fn(|k| x[k] + share * (y[k] - x[k]));
            let between = UniversePos::delta_m(sa.position, sb.position);
            (
                sa.position.try_add(between * share).ok()?,
                mix(sa.local.position_m, sb.local.position_m),
                mix(sa.local.velocity_m_per_s, sb.local.velocity_m_per_s),
                ga + gb,
            )
        }
        PreviewCentre::Fixed(_) => return None,
    };
    let body = host.state_of(id, t_tdb_s)?.0.local;
    let r = std::array::from_fn(|k| body.position_m[k] - local_m[k]);
    let v: [f64; 3] = std::array::from_fn(|k| body.velocity_m_per_s[k] - velocity[k]);
    let (arrival, _) = read_arrival(gm, r, v).ok()?;
    let body_m = DVec3::from_array(r);
    Some(Orbit {
        centre,
        centre_position: position,
        gm_m3_per_s2: gm,
        arrival,
        body_m,
        normal: body_m.cross(DVec3::from_array(v)).try_normalize()?,
        radius_m: objects
            .get(id)?
            .properties
            .get(&pandora_model::PropertyKey::new(
                pandora_model::keys::RADIUS,
            ))
            .map_or(0.0, |q| q.value_si),
    })
}

impl Orbit {
    /// Position relative au centre à `since_s` du passage.
    fn at(&self, since_s: f64) -> Option<[f64; 3]> {
        let arrival = Arrival {
            since_periapsis_s: since_s,
            ..self.arrival
        };
        arrival_state(self.gm_m3_per_s2, &arrival).ok().map(|s| s.0)
    }

    fn same_elements(&self, other: &Arrival) -> bool {
        let a = &self.arrival;
        let relative = |x: f64, y: f64| (x - y).abs() <= SAME_ELEMENTS * y.abs();
        let angle = |x: f64, y: f64| {
            let turn = (x - y).rem_euclid(std::f64::consts::TAU);
            turn.min(std::f64::consts::TAU - turn) <= SAME_ELEMENTS
        };
        relative(a.v_inf_m_per_s, other.v_inf_m_per_s)
            && relative(a.periapsis_m, other.periapsis_m)
            && angle(a.source_longitude_rad, other.source_longitude_rad)
            && angle(a.source_latitude_rad, other.source_latitude_rad)
            && angle(a.side_rad, other.side_rad)
    }
}

/// La ligne tracée et ce dont elle vient.
struct Traced {
    id: ObjectId,
    arrival: Arrival,
    /// Plus grand écart au passage couvert, s.
    span_s: f64,
    preview: OrbitPreview,
}

/// La ligne du visiteur sélectionné, gardée d'une image à l'autre : retracée seulement quand l'hyperbole change.
#[derive(Default)]
pub struct VisitorLine {
    traced: Option<Traced>,
    revisions: u64,
}

impl VisitorLine {
    /// La ligne à tracer ; `None` sans visiteur non lié sélectionné.
    pub fn preview(&self) -> Option<&OrbitPreview> {
        self.traced.as_ref().map(|t| &t.preview)
    }

    /// Une image. `hidden` : un formulaire de création est ouvert, son aperçu a la place. Sans sélection, aucun calcul.
    pub fn update(
        &mut self,
        host: &HostHandle,
        log: &EventLog,
        selected: Option<Selection>,
        t_tdb_s: f64,
        hidden: bool,
    ) {
        let found = match selected {
            Some(Selection::Object(id)) if !hidden => {
                orbit_of(host, log, id, t_tdb_s).map(|orbit| (id, orbit))
            }
            _ => None,
        };
        let Some((id, orbit)) = found else {
            self.traced = None;
            return;
        };
        let since = orbit.arrival.since_periapsis_s;
        if let Some(traced) = &mut self.traced
            && traced.id == id
            && traced.preview.centre == orbit.centre
            && orbit.same_elements(&traced.arrival)
            && since.abs() <= traced.span_s
        {
            traced.preview.body_from_centre_m = orbit.body_m.to_array();
            return;
        }
        let a = orbit.arrival;
        let times = instants(a.periapsis_m, a.v_inf_m_per_s, since);
        let span_s = times.iter().fold(0.0_f64, |m, t| m.max(t.abs()));
        let points: Vec<[f64; 3]> = times.iter().filter_map(|s| orbit.at(*s)).collect();
        self.revisions += 1;
        self.traced = Some(Traced {
            id,
            arrival: a,
            span_s,
            preview: OrbitPreview {
                revision: REVISION_BASE + self.revisions,
                centre: orbit.centre,
                closed: false,
                points_from_centre_m: Arc::from(points),
                body_from_centre_m: orbit.body_m.to_array(),
                body_radius_m: orbit.radius_m,
            },
        });
    }
}

/// La vue du passage : de face (selon la normale au plan de la trajectoire, côté nord de l'écliptique), le point le plus
/// proche vers le bas de l'écran, le centre au milieu.
fn passage_view(orbit: &Orbit, fov_y_rad: f64) -> Option<ViewState> {
    let periapsis = DVec3::from_array(orbit.at(0.0)?).try_normalize()?;
    let normal = if orbit.normal.dot(ECLIPTIC_NORTH_ICRF) < 0.0 {
        -orbit.normal
    } else {
        orbit.normal
    };
    let half_height = (VIEW_PERIAPSIDES * orbit.arrival.periapsis_m).max(VIEW_MIN_HALF_HEIGHT_M);
    let distance = half_height / (0.5 * fov_y_rad).tan();
    let camera = orbit.centre_position.try_add(normal * distance).ok()?;
    let view = CameraView::looking_along(camera, -normal, -periapsis, fov_y_rad);
    let PreviewCentre::Body(centre) = orbit.centre else {
        return None;
    };
    Some(ViewState {
        target: Some(Selection::Object(centre)),
        camera,
        orientation_xyzw: view.orientation.to_array(),
    })
}

/// La caméra à l'arrivée de « Voir le passage » : en orbite autour du centre, face à la trajectoire. Sans hyperbole
/// (orbite devenue liée), le vol vers l'astre.
pub fn framed_rig(
    rig: &CameraRig,
    host: &HostHandle,
    log: &EventLog,
    id: ObjectId,
    t_tdb_s: f64,
) -> CameraRig {
    let view = orbit_of(host, log, id, t_tdb_s)
        .and_then(|orbit| passage_view(&orbit, rig.view().fov_y_rad));
    match view {
        Some(view) => restored_rig(rig, Some(&view), |_| true).0,
        None => rig.fly_to(id),
    }
}
