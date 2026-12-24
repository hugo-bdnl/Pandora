//! Fonctions pures du branchement de l'interface (lot U2d) : conversion TDB vers UTC pour l'affichage, cache de l'état
//! de l'objet sélectionné (le panneau ne doit pas clignoter quand l'hôte tient le verrou) et progression d'un recalcul.
//! `product.rs` les appelle ; rien ici ne touche l'hôte.

use std::time::{Duration, Instant};

use pandora_model::{CategoryRegistry, Object, ObjectId, ObjectStore, SelectedState, Selection};
use pandora_ui::UtcView;
use pandora_world::{FrameState, HostNotice};

/// État sélectionné et son exactitude (`HostHandle::state_of` : vrai si l'état est à la date présentée).
pub type StateEntry = (SelectedState, bool);

/// Conversion TDB vers UTC fournie à l'interface (`UiView::utc_of`). `None` : instant non fini ou avant 1972.
pub fn utc_of(t_tdb_s: f64) -> Option<UtcView> {
    let utc = pandora_world::tdb_s_to_utc(t_tdb_s).ok()?;
    Some(UtcView {
        year: utc.year,
        month: utc.month,
        day: utc.day,
        hour: utc.hour,
        minute: utc.minute,
        second: utc.second,
    })
}

/// Attente maximale de l'état de l'objet sélectionné : celle que l'hôte accorde à l'image (`PRESENTER_PATIENCE`).
pub const STATE_PATIENCE: Duration = Duration::from_millis(4);

/// Relit `read` jusqu'à ce qu'il rende une valeur, au plus `patience`. `HostHandle::state_of` ne prend le verrou du
/// monde que par `try_lock` : à 1 s/s le fil de simulation le tient presque toujours, et une seule tentative par image
/// laissait l'état « approché » en permanence. Une première tentative est toujours faite, même avec `patience` nulle.
pub fn read_with_patience<T>(patience: Duration, mut read: impl FnMut() -> Option<T>) -> Option<T> {
    let begun = Instant::now();
    loop {
        if let Some(value) = read() {
            return Some(value);
        }
        if begun.elapsed() >= patience {
            return None;
        }
        std::thread::yield_now();
    }
}

/// Dernier état connu de l'objet sélectionné. Valeur immuable : `resolve` rend le cache suivant.
#[derive(Debug, Clone, Default)]
pub struct SelectedCache {
    last: Option<(ObjectId, StateEntry)>,
}

impl SelectedCache {
    /// `fetched` : lecture de l'hôte (`None` sous verrou ou objet inconnu). Rend le cache suivant et l'état à afficher :
    /// la lecture si elle existe ; sinon le dernier état du MÊME objet ; rien si la sélection n'est pas un objet ou
    /// a changé.
    pub fn resolve(
        self,
        selected: Option<Selection>,
        fetched: Option<StateEntry>,
    ) -> (Self, Option<StateEntry>) {
        let Some(Selection::Object(id)) = selected else {
            return (Self::default(), None);
        };
        // Une image servie par le cache (verrou tenu) est périmée : jamais exacte (« ≈ » au panneau).
        let shown = fetched.or_else(|| match self.last {
            Some((last_id, (state, _))) if last_id == id => Some((state, false)),
            _ => None,
        });
        let next = Self {
            last: shown.clone().map(|entry| (id, entry)),
        };
        (next, shown)
    }
}

/// L'objet sélectionné tant que l'image le montre. La table d'objets est lue après l'échantillonnage de l'image : elle
/// peut déjà ne plus contenir un corps (impact, suppression) que l'image dessine encore. L'interface le lâcherait une
/// image avant que son survivant ne le remplace. Valeur immuable : `resolve` rend la suivante.
#[derive(Debug, Clone, Default)]
pub struct KeptSelection {
    /// Dernières valeurs connues de l'objet sélectionné.
    object: Option<Object>,
    /// (table de l'hôte, la même avec l'objet) : gardées pour que la table rendue ne change pas d'une image à l'autre
    /// (les index de l'interface ne se reconstruisent que si elle change).
    merged: Option<(ObjectStore, ObjectStore)>,
}

impl KeptSelection {
    /// La table à donner à l'interface : `objects`, complétée de l'objet sélectionné si `frame` le contient encore et
    /// plus elle. Rien n'est inventé : ce sont ses dernières valeurs lues.
    pub fn resolve(
        self,
        objects: ObjectStore,
        categories: &CategoryRegistry,
        selected: Option<Selection>,
        frame: &FrameState,
    ) -> (Self, ObjectStore) {
        let Some(Selection::Object(id)) = selected else {
            return (Self::default(), objects);
        };
        if let Some(object) = objects.get(id) {
            let next = Self {
                object: Some(object.clone()),
                merged: None,
            };
            return (next, objects);
        }
        let kept = self
            .object
            .filter(|o| o.id == id && frame.objects.iter().any(|s| s.id == id));
        let Some(object) = kept else {
            return (Self::default(), objects);
        };
        let merged = match self.merged {
            Some((base, merged)) if base.table_id() == objects.table_id() => merged,
            _ => match objects.with_object(object.clone(), categories) {
                Ok(merged) => merged,
                Err(_) => return (Self::default(), objects),
            },
        };
        let next = Self {
            object: Some(object),
            merged: Some((objects, merged.clone())),
        };
        (next, merged)
    }
}

/// Fraction de recalcul à afficher après `notice` (`HostNotice::Progress`) : `Some(f)` pour `f` dans [0 ; 1[, `None`
/// à 1 (recalcul fini) ; toute autre notice, ou une fraction non finie, laisse `previous`.
pub fn progress_after(previous: Option<f64>, notice: &HostNotice) -> Option<f64> {
    match notice {
        HostNotice::Progress { replay_fraction } if replay_fraction.is_finite() => {
            (*replay_fraction < 1.0).then_some(replay_fraction.max(0.0))
        }
        _ => previous,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, glam::DVec3};
    use pandora_model::galactic::solar_system_origin;
    use pandora_model::{EventId, ModelId, Provenance, StateVector};
    use pandora_navigation::NavTarget;
    use pandora_navigation::pick::{MARKER_PICK_RADIUS_PX, MARKER_THRESHOLD_PX, pick};
    use pandora_render::markers::{
        MARKER_HALF_PX, MARKER_THRESHOLD_PX as RENDER_THRESHOLD_PX, project_to_px,
    };
    use pandora_world::{UtcDateTime, utc_to_tdb_s};

    fn entry(distance_m: f64, exact: bool) -> StateEntry {
        (
            SelectedState {
                position: solar_system_origin(),
                local: StateVector {
                    position_m: [0.0; 3],
                    velocity_m_per_s: [0.0; 3],
                },
                heliocentric: None,
                distance_to_sun_m: Some(distance_m),
                provenance: Provenance::Created { event: EventId(1) },
                state_anchor_tdb_s: 0.0,
                model: ModelId("kepler".into()),
            },
            exact,
        )
    }

    fn dist(e: &Option<StateEntry>) -> Option<f64> {
        e.as_ref().and_then(|(s, _)| s.distance_to_sun_m)
    }

    fn sel(id: u64) -> Option<Selection> {
        Some(Selection::Object(ObjectId(id)))
    }

    #[test]
    fn the_selected_state_survives_one_locked_frame() {
        let cache = SelectedCache::default();
        let (cache, shown) = cache.resolve(sel(3), Some(entry(1.0, true)));
        assert_eq!(dist(&shown), Some(1.0));
        // Verrou tenu : le dernier état est rendu, avec son exactitude.
        let (cache, shown) = cache.resolve(sel(3), None);
        assert_eq!(dist(&shown), Some(1.0));
        assert!(
            shown.is_some_and(|(_, exact)| !exact),
            "une image servie par le cache n'est jamais exacte"
        );
        // Une nouvelle lecture remplace l'ancienne.
        let (cache, shown) = cache.resolve(sel(3), Some(entry(2.0, false)));
        assert_eq!(dist(&shown), Some(2.0));
        assert!(shown.is_some_and(|(_, exact)| !exact));
        // Sélection changée : pas d'état d'un autre objet, et l'ancien est oublié.
        let (cache, shown) = cache.resolve(sel(4), None);
        assert!(shown.is_none());
        let (cache, shown) = cache.resolve(sel(3), None);
        assert!(shown.is_none(), "l'ancien état de l'objet 3 est oublié");
        // Plus d'objet sélectionné : rien, même si l'hôte répond.
        let (cache, _) = cache.resolve(sel(3), Some(entry(5.0, true)));
        let (cache, shown) = cache.resolve(None, Some(entry(9.0, true)));
        assert!(shown.is_none());
        let (_, shown) = cache.resolve(sel(3), None);
        assert!(shown.is_none());
    }

    #[test]
    fn a_busy_lock_is_retried_within_the_patience_then_given_up() {
        let mut calls = 0;
        let got = read_with_patience(Duration::from_secs(1), || {
            calls += 1;
            (calls == 3).then_some(calls)
        });
        assert_eq!(got, Some(3), "le verrou libéré à la 3e tentative est pris");
        let mut calls = 0;
        let got: Option<u32> = read_with_patience(Duration::ZERO, || {
            calls += 1;
            None
        });
        assert_eq!((got, calls), (None, 1), "une tentative au moins, pas plus");
        let begun = Instant::now();
        let none: Option<u32> = read_with_patience(Duration::from_millis(20), || None);
        assert!(none.is_none() && begun.elapsed() < Duration::from_millis(500));
    }

    fn progress(f: f64) -> HostNotice {
        HostNotice::Progress { replay_fraction: f }
    }

    #[test]
    fn progress_reaches_the_ui_and_clears_at_one() {
        assert_eq!(progress_after(None, &progress(0.5)), Some(0.5));
        assert_eq!(progress_after(Some(0.5), &progress(1.0)), None);
        assert_eq!(progress_after(Some(0.5), &progress(1.5)), None);
        assert_eq!(progress_after(None, &progress(0.0)), Some(0.0));
        assert_eq!(progress_after(Some(0.2), &progress(f64::NAN)), Some(0.2));
        let other = HostNotice::EventApplied(EventId(4));
        assert_eq!(progress_after(Some(0.2), &other), Some(0.2));
    }

    #[test]
    fn ef07_the_displayed_date_equals_the_jumped_date() {
        // 20 dates réparties sur 1976-2076 : date civile -> TDB -> `utc_of` redonne la même date à la seconde.
        for i in 0..20_u32 {
            let utc = UtcDateTime {
                year: 1976 + 5 * i32::try_from(i).expect("petit"),
                month: u8::try_from(1 + i % 12).expect("mois"),
                day: u8::try_from(1 + (i * 7) % 28).expect("jour"),
                hour: u8::try_from(i % 24).expect("heure"),
                minute: u8::try_from((i * 13) % 60).expect("minute"),
                second: f64::from((i * 29) % 60),
            };
            let t = utc_to_tdb_s(&utc).expect("dans la table");
            let back = utc_of(t).expect("convertible");
            assert_eq!(
                (back.year, back.month, back.day, back.hour, back.minute),
                (utc.year, utc.month, utc.day, utc.hour, utc.minute),
                "{utc:?}"
            );
            assert!(
                (back.second - utc.second).abs() < 1.0e-3,
                "{utc:?} {back:?}"
            );
        }
        assert!(utc_of(f64::NAN).is_none());
        assert!(utc_of(-1.0e12).is_none(), "avant 1972");
    }

    #[test]
    fn pick_constants_equal_the_render_marker_constants() {
        assert_eq!(MARKER_THRESHOLD_PX, RENDER_THRESHOLD_PX);
        assert_eq!(MARKER_PICK_RADIUS_PX, f64::from(MARKER_HALF_PX));
    }

    /// Suite pseudo-aléatoire reproductible (graine fixe) dans [0 ; 1[.
    fn lcg(state: &mut u64) -> f64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*state >> 11) as f64 / (1_u64 << 53) as f64
    }

    #[test]
    fn pick_projection_matches_the_render_projection() {
        // Chaque point : un petit corps (rayon 1 m, donc prise = MARKER_PICK_RADIUS_PX). Le bord de la prise, mesuré
        // dans une direction du plan image, doit tomber à 1e-3 px du centre projeté par le rendu.
        let size = [1920_u32, 1080];
        let camera = CameraView::looking_along(
            solar_system_origin()
                .try_add(DVec3::new(4.0e11, 0.0, 0.0))
                .expect("position"),
            DVec3::NEG_X,
            DVec3::Z,
            DEFAULT_FOV_Y_RAD,
        );
        let mut seed = 0x5EED_u64;
        let mut checked = 0;
        for i in 0..1000_u64 {
            let depth = 1.0e9 + 3.0e11 * lcg(&mut seed);
            let half = depth * (DEFAULT_FOV_Y_RAD * 0.5).tan();
            let y = (lcg(&mut seed) * 2.0 - 1.0) * half * 1.7;
            let z = (lcg(&mut seed) * 2.0 - 1.0) * half;
            let position = camera
                .position
                .try_add(DVec3::new(-depth, y, z))
                .expect("position");
            let target = NavTarget {
                id: ObjectId(i),
                position,
                radius_m: 1.0,
                min_altitude_m: 0.0,
                is_light_source: false,
                shape: None,
            };
            let Some(centre) = project_to_px(&camera, position, size) else {
                continue;
            };
            let (r, eps) = (MARKER_PICK_RADIUS_PX as f32, 1.0e-3_f32);
            let dir = if i % 2 == 0 { [1.0, 0.0] } else { [0.0, 1.0] };
            let at = |d: f32| [centre[0] + dir[0] * d, centre[1] + dir[1] * d];
            let targets = std::slice::from_ref(&target);
            assert_eq!(
                pick(&camera, size, at(r - eps), targets),
                Some(ObjectId(i)),
                "point {i} : bord intérieur manqué"
            );
            assert_eq!(
                pick(&camera, size, at(r + eps), targets),
                None,
                "point {i} : bord extérieur pris"
            );
            checked += 1;
        }
        assert!(checked >= 900, "{checked} points devant la caméra");
    }
}
