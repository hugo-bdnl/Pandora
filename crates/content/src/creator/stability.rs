//! Avertissements de stabilité S-1 à S-7 (CRA § 6, EF-50 (1)) sur les éléments osculateurs à `t_e`. Jamais bloquants ;
//! l'absence d'avertissement ne veut pas dire « stable ».
//!
//! L'inclinaison mutuelle `i` (angle entre les moments cinétiques) fixe trois zones : prograde (`cos i > √(3/5)`),
//! Kozai, rétrograde (`cos i ≤ −√(3/4)`, soit `i ≥ 150°`). S-1 et S-2 n'en dépendent pas.
//!
//! Sources : [BG06] Barnes, Greenberg 2006 éq. 2 et Petrovich 2015 (S-3) ; [RF20] Rosario-Franco et al. 2020 (S-4) ;
//! Domingos et al. 2006 via Cuntz et al. 2013 (S-5) ; [Q21] Quarles et al. 2021 éq. 9 (S-4, S-5 inclinées) ;
//! [HW99] Holman, Wiegert 1999 éq. 1 et 3 (S-6, S-7 progrades) ; [Q20] Quarles et al. 2020 Table 4 (S-6 inclinée) ;
//! [G24] Georgakarakos et al. 2024 éq. 10 à 12 (S-7 inclinée) ; limites des zones : Grishin et al. 2017 § 3.1,
//! Bhaskar, Perets 2024 § 10 ; S-2 : règle R-1 d'`impacts.md`.

use pandora_model::ObjectId;
use pandora_sim::ConicElements;
use pandora_sim::det_math;
use pandora_sim::elements_from_state;
use pandora_sim::tidal::{fluid_roche_limit_m, osculating_periapsis_m, roche_applies};

use super::placement::Centre;
use super::system::{
    COMPANION_MAX_FRACTION, COMPANION_MIN_FRACTION, Host, SystemBody, centre_of, centre_of_body,
    dot, hosts, norm, sub,
};

/// Excentricité maximale de la paire pour S-6 (toute inclinaison) et pour S-7 prograde.
const S6_E_MAX: f64 = 0.8;
const S7_E_MAX: f64 = 0.7;
/// Domaine de [G24] : excentricité maximale de la paire pour S-7 hors prograde.
const S7_INCLINED_E_MAX: f64 = 0.9;
/// Excentricité maximale de la planète hors prograde : planète d'une lune ([Q21]) ou autour d'une paire ([G24]).
const INCLINED_PLANET_E_MAX: f64 = 0.8;
/// S-6 rétrograde : avertir au-delà de `1,5 L_r` (convention, CRA § 6).
const S6_RETROGRADE_FACTOR: f64 = 1.5;
/// S-7 hors prograde : marge de 10 % sur les limites intérieure et extérieure de [G24] § 3.
const S7_INNER_FACTOR: f64 = 0.9;
const S7_OUTER_FACTOR: f64 = 1.1;

/// Critère atteint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Criterion {
    /// Contact.
    S1,
    /// Limite de Roche.
    S2,
    /// Deux planètes du même centre.
    S3,
    /// Lune prograde.
    S4,
    /// Lune rétrograde.
    S5,
    /// Planète autour d'une étoile d'une paire.
    S6,
    /// Planète autour des deux étoiles.
    S7,
}

/// Un avertissement « orbite probablement instable » (TX-07).
#[derive(Debug, Clone, PartialEq)]
pub struct StabilityWarning {
    pub criterion: Criterion,
    /// Astres concernés, celui dont l'orbite est jugée en tête.
    pub bodies: Vec<ObjectId>,
}

/// Résultat : avertissements, et astres dont la stabilité n'est pas évaluée (TX-08 : excentricité hors du domaine,
/// orbite non liée, inclinaison sans limite publiée, issue dépendant de la phase ou système triple).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stability {
    pub warnings: Vec<StabilityWarning>,
    pub not_evaluated: Vec<ObjectId>,
}

impl Stability {
    fn warn(&mut self, criterion: Criterion, bodies: &[ObjectId]) {
        self.warnings.push(StabilityWarning {
            criterion,
            bodies: bodies.to_vec(),
        });
    }

    fn skip(&mut self, body: ObjectId) {
        if !self.not_evaluated.contains(&body) {
            self.not_evaluated.push(body);
        }
    }
}

/// S-3 : `(p/a, crit)` de deux planètes `(μ, a, e)` autour d'un centre `μ_centre` ; instable probable si `p/a <= crit`.
pub fn s3_hill_pair(mu_centre: f64, first: (f64, f64, f64), second: (f64, f64, f64)) -> (f64, f64) {
    let ((gm1, a1, e1), (gm2, a2, e2)) = if first.1 <= second.1 {
        (first, second)
    } else {
        (second, first)
    };
    let total = mu_centre + gm1 + gm2;
    let (mu1, mu2) = (gm1 / total, gm2 / total);
    let alpha = mu1 + mu2;
    let delta = (a2 / a1).sqrt();
    let gamma = |e: f64| ((1.0 - e) * (1.0 + e)).sqrt();
    let momentum = mu1 * gamma(e1) + mu2 * gamma(e2) * delta;
    let p_over_a = (mu1 + mu2 / (delta * delta)) * (momentum * momentum) / (alpha * alpha * alpha);
    let crit = 1.0 + det_math::pow(3.0, 4.0 / 3.0) * mu1 * mu2 / det_math::pow(alpha, 4.0 / 3.0);
    (p_over_a, crit)
}

/// S-3, condition des apsides de Petrovich 2015 : `(r_ap, Y)` des deux mêmes planètes ; pas d'avertissement si
/// `r_ap > Y`.
pub fn s3_apsides(mu_centre: f64, first: (f64, f64, f64), second: (f64, f64, f64)) -> (f64, f64) {
    let ((gm1, a1, e1), (gm2, a2, e2)) = if first.1 <= second.1 {
        (first, second)
    } else {
        (second, first)
    };
    let total = mu_centre + gm1 + gm2;
    let r_ap = a2 * (1.0 - e2) / (a1 * (1.0 + e1));
    let y = 2.4 * det_math::cbrt(gm1.max(gm2) / total) * (a2 / a1).sqrt() + 1.15;
    (r_ap, y)
}

/// S-4 : fraction de `R_H` d'une lune prograde (`e_p` planète, `e_s` lune).
pub fn s4_prograde_fraction(e_planet: f64, e_moon: f64) -> f64 {
    0.4031 * (1.0 - 1.1230 * e_planet - 0.1862 * e_moon)
}

/// S-5 : fraction de `R_H` d'une lune rétrograde.
pub fn s5_retrograde_fraction(e_planet: f64, e_moon: f64) -> f64 {
    0.9309 * (1.0 - 1.0764 * e_planet - 0.9812 * e_moon + 0.9446 * e_planet * e_moon)
}

/// S-6 ([HW99] éq. 1) : demi-grand axe maximal autour d'une étoile ; `mu` = fraction de masse de l'AUTRE étoile.
pub fn s6_limit_m(a_binary_m: f64, mu: f64, e: f64) -> f64 {
    a_binary_m
        * (0.464 - 0.380 * mu - 0.631 * e + 0.586 * mu * e + 0.150 * e * e - 0.198 * mu * e * e)
}

/// S-7 ([HW99] éq. 3) : demi-grand axe minimal autour des deux étoiles ; `mu` = fraction de la plus petite masse.
pub fn s7_limit_m(a_binary_m: f64, mu: f64, e: f64) -> f64 {
    a_binary_m
        * (1.60 + 5.10 * e - 2.22 * e * e + 4.12 * mu - 4.27 * e * mu - 5.09 * mu * mu
            + 4.61 * e * e * mu * mu)
}

/// [Q21] éq. 9 : fraction de `R_H` sous laquelle une lune rétrograde survit à toutes les phases (`e_p` planète).
pub fn q21_low_fraction(e_planet: f64) -> f64 {
    0.6684 * (1.0 - 1.236 * e_planet)
}

/// `L_r` ([Q20] Table 4, 180°) : demi-grand axe sous lequel toutes les phases survivent autour d'une étoile ; `mu` =
/// fraction de masse de l'AUTRE étoile.
pub fn s6_retrograde_limit_m(a_binary_m: f64, mu: f64, e: f64) -> f64 {
    a_binary_m
        * (0.617 - 0.457 * mu - 0.787 * e + 0.586 * mu * e + 0.163 * e * e - 0.128 * mu * e * e)
}

/// `(L_i, L_e)` ([G24] éq. 10 à 12), autour des deux étoiles : en deçà de `L_i` aucune phase ne survit, au-delà de
/// `L_e` toutes. `mu` = fraction de la plus petite masse (> 0), `e` de la paire, `p` = `e` de la planète, `i` en radians.
pub fn s7_inclined_limits_m(a_binary_m: f64, mu: f64, e: f64, p: f64, i: f64) -> (f64, f64) {
    let l = det_math::ln(mu) * std::f64::consts::LOG10_E;
    let inner = 0.20729 - 0.32875 * l + 0.10339 * i + 0.58433 * e + 0.36623 * p
        - 0.25569 * l * l
        - 0.06425 * i * i
        - 0.38387 * e * e
        + 1.01951 * p * p
        + 0.26910 * l * e
        + 0.38912 * l * p
        - 0.19863 * i * e
        - 0.25361 * l * e * e
        - 0.30333 * l * p * p
        + 0.09080 * i * i * e
        - 0.05955 * l * l * l;
    let outer = 0.23612 - 0.29377 * l + 0.22710 * i + 1.06753 * e + 0.62109 * p
        - 0.21512 * l * l
        - 0.06648 * i * i
        - 1.52936 * e * e
        - 0.4748 * p * p
        - 0.31329 * i * e
        - 0.00869 * i * p
        + 0.11846 * i * i * e
        - 0.03932 * l * l * l
        - 0.00933 * i * i * i
        + 0.87506 * e * e * e
        + 1.25895 * p * p * p;
    (
        a_binary_m * det_math::pow(10.0, inner),
        a_binary_m * det_math::pow(10.0, outer),
    )
}

/// Zone d'inclinaison mutuelle (CRA § 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Prograde,
    Kozai,
    Retrograde,
}

/// Inclinaison mutuelle de deux orbites.
#[derive(Debug, Clone, Copy)]
struct Tilt {
    zone: Zone,
    inclination_rad: f64,
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Angle entre deux moments cinétiques. Sans division : un moment nul ne donne aucune valeur non finie (zone de Kozai).
fn tilt(first: [f64; 3], second: [f64; 3]) -> Tilt {
    let along = dot(first, second);
    let norms = norm(first) * norm(second);
    let zone = if along > 0.6_f64.sqrt() * norms {
        Zone::Prograde
    } else if norms > 0.0 && along <= -(0.75_f64.sqrt()) * norms {
        Zone::Retrograde
    } else {
        Zone::Kozai
    };
    Tilt {
        zone,
        inclination_rad: det_math::atan2(norm(cross(first, second)), along),
    }
}

/// Issue d'un critère pour une orbite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Clear,
    Unstable,
    NotEvaluated,
}

/// Première condition vraie : avertir, sinon non évaluée, sinon rien.
fn verdict(unstable: bool, unknown: bool) -> Verdict {
    if unstable {
        Verdict::Unstable
    } else if unknown {
        Verdict::NotEvaluated
    } else {
        Verdict::Clear
    }
}

/// S-4 et S-5 : lune d'orbite `el` autour d'une planète d'excentricité `e_planet` et de rayon de Hill `hill_m`.
fn moon_verdict(
    tilt: Tilt,
    e_planet: f64,
    hill_m: f64,
    el: &ConicElements,
) -> (Criterion, Verdict) {
    // S-4 ou S-5 selon le sens ; les zones prograde et rétrograde sont de part et d'autre de 90°.
    let criterion = if tilt.inclination_rad < std::f64::consts::FRAC_PI_2 {
        Criterion::S4
    } else {
        Criterion::S5
    };
    if tilt.zone != Zone::Prograde && e_planet > INCLINED_PLANET_E_MAX {
        return (criterion, Verdict::NotEvaluated);
    }
    let low_m = q21_low_fraction(e_planet) * hill_m;
    let found = match tilt.zone {
        Zone::Prograde => verdict(
            el.a_m > s4_prograde_fraction(e_planet, el.e) * hill_m,
            false,
        ),
        Zone::Kozai => verdict(el.a_m > low_m, true),
        Zone::Retrograde => {
            let high_m = s5_retrograde_fraction(e_planet, el.e) * hill_m;
            verdict(el.a_m > high_m.max(low_m), el.a_m * (1.0 + el.e) > low_m)
        }
    };
    (criterion, found)
}

/// S-6 : planète d'orbite `el` autour d'une étoile d'une paire.
fn s6_verdict(tilt: Tilt, binary: &ConicElements, mu: f64, el: &ConicElements) -> Verdict {
    if binary.e > S6_E_MAX {
        return Verdict::NotEvaluated;
    }
    let apoapsis_m = el.a_m * (1.0 + el.e);
    let retrograde_m = s6_retrograde_limit_m(binary.a_m, mu, binary.e);
    match tilt.zone {
        Zone::Prograde => {
            let limit_m = s6_limit_m(binary.a_m, mu, binary.e);
            verdict(el.a_m > limit_m, apoapsis_m > limit_m)
        }
        Zone::Kozai => verdict(el.a_m > retrograde_m, true),
        Zone::Retrograde => verdict(
            el.a_m > S6_RETROGRADE_FACTOR * retrograde_m,
            apoapsis_m > retrograde_m,
        ),
    }
}

/// S-7 : planète d'orbite `el` autour du barycentre d'une paire.
fn s7_verdict(tilt: Tilt, binary: &ConicElements, mu: f64, el: &ConicElements) -> Verdict {
    if tilt.zone == Zone::Prograde {
        if binary.e > S7_E_MAX {
            return Verdict::NotEvaluated;
        }
        let limit_m = s7_limit_m(binary.a_m, mu, binary.e);
        return verdict(el.a_m < limit_m, el.a_m * (1.0 - el.e) < limit_m);
    }
    if binary.e > S7_INCLINED_E_MAX || el.e > INCLINED_PLANET_E_MAX {
        return Verdict::NotEvaluated;
    }
    let (inner_m, outer_m) =
        s7_inclined_limits_m(binary.a_m, mu, binary.e, el.e, tilt.inclination_rad);
    verdict(
        el.a_m < S7_INNER_FACTOR * inner_m,
        el.a_m < S7_OUTER_FACTOR * outer_m,
    )
}

/// Éléments osculateurs (repère ICRF) du corps de centre `body` autour de `centre` ; `None` : non liée ou rectiligne.
fn elements(body: &Centre, centre: &Centre) -> Option<ConicElements> {
    elements_from_state(
        sub(body.position_m, centre.position_m),
        sub(body.velocity_m_per_s, centre.velocity_m_per_s),
        centre.gm_m3_per_s2 + body.gm_m3_per_s2,
        0.0,
    )
    .ok()
}

/// Normale du moment cinétique de `a` autour de `b`.
fn orbit_normal(a: &Centre, b: &Centre) -> [f64; 3] {
    let r = sub(a.position_m, b.position_m);
    let v = sub(a.velocity_m_per_s, b.velocity_m_per_s);
    cross(r, v)
}

/// S-1 et S-2 entre un corps et son centre.
fn contact_and_roche(out: &mut Stability, body: &SystemBody, host: &SystemBody) {
    let q = osculating_periapsis_m(
        host.gm_m3_per_s2 + body.gm_m3_per_s2,
        sub(body.state.position_m, host.state.position_m),
        sub(body.state.velocity_m_per_s, host.state.velocity_m_per_s),
    );
    let pair = [body.id, host.id];
    if q <= host.radius_m + body.radius_m {
        out.warn(Criterion::S1, &pair);
    }
    let (primary, secondary) = if host.gm_m3_per_s2 >= body.gm_m3_per_s2 {
        (host, body)
    } else {
        (body, host)
    };
    let (mu_p, mu_s) = (primary.gm_m3_per_s2, secondary.gm_m3_per_s2);
    if roche_applies(mu_p, mu_s) && q <= fluid_roche_limit_m(secondary.radius_m, mu_p, mu_s) {
        out.warn(Criterion::S2, &pair);
    }
}

struct Assessment<'a> {
    system: &'a [SystemBody],
    hosts: Vec<Option<Host>>,
    out: Stability,
}

impl Assessment<'_> {
    /// Inscrit l'issue d'un critère ; le corps jugé est en tête de `cited`.
    fn record(&mut self, found: Verdict, criterion: Criterion, cited: &[ObjectId]) {
        match found {
            Verdict::Unstable => self.out.warn(criterion, cited),
            Verdict::NotEvaluated => self.out.skip(cited[0]),
            Verdict::Clear => {}
        }
    }

    fn index(&self, id: ObjectId) -> Option<usize> {
        self.system.iter().position(|b| b.id == id)
    }

    /// Fraction de masse de `b` face à `host`.
    fn fraction(&self, b: usize, host: usize) -> f64 {
        let (mb, mh) = (self.system[b].gm_m3_per_s2, self.system[host].gm_m3_per_s2);
        mb / (mh + mb)
    }

    fn any_changed(&self, bodies: &[usize]) -> bool {
        bodies.iter().any(|&b| self.system[b].changed)
    }

    fn involves(&self, host: Host, id: ObjectId) -> bool {
        match host {
            Host::Body(a) => a == id,
            Host::Pair(a, b) => a == id || b == id,
        }
    }

    /// Corps que `host` désigne.
    fn members(&self, host: Host) -> Vec<usize> {
        match host {
            Host::Body(a) => self.index(a).into_iter().collect(),
            Host::Pair(a, b) => [a, b].iter().filter_map(|&id| self.index(id)).collect(),
        }
    }

    /// Un compagnon `j` dans un système triple (son hôte est une paire, a un autre compagnon ou tourne lui-même autour
    /// d'un autre corps) n'est pas évalué.
    fn companion_in_triple(&mut self, j: usize, host: Host) {
        let system = self.system;
        let triple = match host {
            Host::Pair(..) => {
                let mut cited = self.members(host);
                cited.push(j);
                self.any_changed(&cited)
            }
            Host::Body(id) => {
                let Some(h) = self.index(id) else {
                    return;
                };
                let others = (0..system.len()).filter(|&k| {
                    k != j
                        && self.hosts[k] == Some(host)
                        && self.fraction(k, h) >= COMPANION_MIN_FRACTION
                });
                let above = self.hosts[h]
                    .filter(|&above| !self.involves(above, system[j].id))
                    .map(|above| self.members(above))
                    .unwrap_or_default();
                others
                    .chain(above)
                    .any(|third| self.any_changed(&[j, h, third]))
            }
        };
        if triple {
            self.out.skip(system[j].id);
        }
    }

    /// Le corps `j`, autour de la paire `(a, b)`, n'est pas évalué si elle a un troisième compagnon ou tourne elle-même
    /// autour d'un autre corps.
    fn pair_in_triple(&mut self, j: usize, a: usize, b: usize) {
        let system = self.system;
        let pair = Host::Pair(system[a].id, system[b].id);
        let pair_gm = system[a].gm_m3_per_s2 + system[b].gm_m3_per_s2;
        let third_companions = (0..system.len()).filter(|&k| {
            let of = |h: usize| {
                self.hosts[k] == Some(Host::Body(system[h].id))
                    && self.fraction(k, h) >= COMPANION_MIN_FRACTION
            };
            let gm = system[k].gm_m3_per_s2;
            ![j, a, b].contains(&k)
                && (of(a)
                    || of(b)
                    || (self.hosts[k] == Some(pair)
                        && gm / (pair_gm + gm) >= COMPANION_MIN_FRACTION))
        });
        let above = [(a, b), (b, a)]
            .into_iter()
            .filter_map(|(member, partner)| {
                self.hosts[member]
                    .filter(|&host| !self.involves(host, system[partner].id))
                    .map(|host| self.members(host))
            });
        let triple = third_companions
            .chain(above.flatten())
            .any(|third| self.any_changed(&[j, a, b, third]));
        if triple {
            self.out.skip(system[j].id);
        }
    }

    /// S-2 et S-7 du corps `j` autour de la paire `(a, b)`, sur son orbite autour de leur barycentre.
    fn circumbinary(&mut self, j: usize, a: usize, b: usize) {
        let system = self.system;
        self.pair_in_triple(j, a, b);
        if !self.any_changed(&[j, a, b]) {
            return;
        }
        let (a, b) = if system[a].id <= system[b].id {
            (a, b)
        } else {
            (b, a)
        };
        let (body, first, second) = (&system[j], &system[a], &system[b]);
        let cited = [body.id, first.id, second.id];
        let (first_centre, second_centre) = (centre_of_body(first), centre_of_body(second));
        let pair = Centre::pair(&first_centre, &second_centre);
        let own = centre_of_body(body);
        let (mu_p, mu_s) = (pair.gm_m3_per_s2, body.gm_m3_per_s2);
        let q = osculating_periapsis_m(
            mu_p + mu_s,
            sub(own.position_m, pair.position_m),
            sub(own.velocity_m_per_s, pair.velocity_m_per_s),
        );
        if roche_applies(mu_p, mu_s) && q <= fluid_roche_limit_m(body.radius_m, mu_p, mu_s) {
            self.out.warn(Criterion::S2, &cited);
        }
        let Some(binary) = elements(&first_centre, &second_centre) else {
            self.out.skip(body.id);
            return;
        };
        // Non lié à la paire : l'étoile posée à l'intérieur de l'orbite éjecte ou absorbe le corps (CRA § 6).
        let Some(el) = elements(&own, &pair) else {
            self.out.warn(Criterion::S7, &cited);
            return;
        };
        let mu = self.fraction(a, b).min(self.fraction(b, a));
        let tilt = tilt(
            orbit_normal(&own, &pair),
            orbit_normal(&first_centre, &second_centre),
        );
        self.record(s7_verdict(tilt, &binary, mu, &el), Criterion::S7, &cited);
    }

    /// S-4 et S-5 : la lune `j` de la planète `h`, dont `c` est l'étoile.
    fn moon(&mut self, j: usize, h: usize, c: usize, binary: &ConicElements, el: &ConicElements) {
        let system = self.system;
        let (body, host, star) = (&system[j], &system[h], &system[c]);
        let hill_m = binary.a_m * det_math::cbrt(host.gm_m3_per_s2 / (3.0 * star.gm_m3_per_s2));
        let host_centre = centre_of_body(host);
        let tilt = tilt(
            orbit_normal(&centre_of_body(body), &host_centre),
            orbit_normal(&host_centre, &centre_of_body(star)),
        );
        let (criterion, found) = moon_verdict(tilt, binary.e, hill_m, el);
        self.record(found, criterion, &[body.id, host.id]);
    }

    /// S-4 à S-7 : le corps léger `j`, d'orbite `el` autour de `h`, face aux compagnons de `h`.
    fn companions(&mut self, j: usize, h: usize, el: &ConicElements) {
        let system = self.system;
        let (body, host) = (&system[j], &system[h]);
        for (c, other) in system.iter().enumerate() {
            let is_companion = c != j
                && c != h
                && (self.hosts[c] == Some(Host::Body(host.id))
                    || self.hosts[h].is_some_and(|above| self.involves(above, other.id)));
            let mu = self.fraction(c, h);
            if !is_companion
                || mu < COMPANION_MIN_FRACTION
                || !(body.changed || host.changed || other.changed)
            {
                continue;
            }
            let (host_centre, other_centre) = (centre_of_body(host), centre_of_body(other));
            let Some(binary) = elements(&host_centre, &other_centre) else {
                self.out.skip(body.id);
                continue;
            };
            if mu > COMPANION_MAX_FRACTION {
                // L'hôte est la planète, le compagnon son étoile.
                self.moon(j, h, c, &binary, el);
                continue;
            }
            let separation = norm(sub(host.state.position_m, other.state.position_m));
            let beyond =
                |b: &SystemBody| norm(sub(body.state.position_m, b.state.position_m)) > separation;
            if beyond(host) && beyond(other) {
                // Une étoile posée à l'intérieur de l'orbite : le corps entoure désormais la paire.
                self.circumbinary(j, h, c);
                continue;
            }
            let tilt = tilt(
                orbit_normal(&centre_of_body(body), &host_centre),
                orbit_normal(&host_centre, &other_centre),
            );
            let found = s6_verdict(tilt, &binary, mu, el);
            self.record(found, Criterion::S6, &[body.id, other.id]);
        }
    }

    /// S-3 non évaluée : les deux planètes sont symétriques, on cite celles qui sont changées, les deux si seul leur
    /// centre l'est.
    fn skip_siblings(&mut self, first: &SystemBody, second: &SystemBody) {
        let neither = !(first.changed || second.changed);
        for body in [first, second] {
            if body.changed || neither {
                self.out.skip(body.id);
            }
        }
    }

    /// S-3 entre `j` et les corps légers suivants de même centre.
    fn siblings(&mut self, j: usize, host: Host, centre: &Centre, el: &ConicElements) {
        let system = self.system;
        let body = &system[j];
        let host_changed = self.any_changed(&self.members(host));
        for (k, other) in system.iter().enumerate().skip(j + 1) {
            if self.hosts[k] != Some(host)
                || other.gm_m3_per_s2 / (centre.gm_m3_per_s2 + other.gm_m3_per_s2)
                    >= COMPANION_MIN_FRACTION
                || !(body.changed || other.changed || host_changed)
            {
                continue;
            }
            let other_centre = centre_of_body(other);
            let Some(second) = elements(&other_centre, centre) else {
                continue;
            };
            let first = (body.gm_m3_per_s2, el.a_m, el.e);
            let second = (other.gm_m3_per_s2, second.a_m, second.e);
            let (p_over_a, crit) = s3_hill_pair(centre.gm_m3_per_s2, first, second);
            let (r_ap, y) = s3_apsides(centre.gm_m3_per_s2, first, second);
            let reached = p_over_a <= crit && r_ap <= y;
            let zone = tilt(
                orbit_normal(&centre_of_body(body), centre),
                orbit_normal(&other_centre, centre),
            )
            .zone;
            match zone {
                Zone::Prograde if reached => self.out.warn(Criterion::S3, &[body.id, other.id]),
                Zone::Kozai => self.skip_siblings(body, other),
                Zone::Retrograde if reached => self.skip_siblings(body, other),
                Zone::Prograde | Zone::Retrograde => {}
            }
        }
    }

    fn body(&mut self, j: usize, root: Option<usize>) {
        let system = self.system;
        let body = &system[j];
        let Some(host) = self.hosts[j] else {
            // Lié à rien : non évalué, sauf la racine. Un corps non modifié l'est par la modification d'un plus lourd.
            let heavier_changed = system
                .iter()
                .any(|b| b.changed && b.gm_m3_per_s2 > body.gm_m3_per_s2);
            if root != Some(j) && (body.changed || heavier_changed) {
                self.out.skip(body.id);
            }
            return;
        };
        let Some(centre) = centre_of(system, host) else {
            return;
        };
        let members = self.members(host);
        if let (Host::Body(_), Some(&h)) = (host, members.first())
            && self.any_changed(&[j, h])
        {
            contact_and_roche(&mut self.out, body, &system[h]);
        }
        let orbit = elements(&centre_of_body(body), &centre);
        let unbound_matters = body.changed || self.any_changed(&members);
        // Un compagnon (10 % ou plus) n'est pas une « planète » : S-3 à S-7 ne le jugent pas.
        if body.gm_m3_per_s2 / (centre.gm_m3_per_s2 + body.gm_m3_per_s2) >= COMPANION_MIN_FRACTION {
            if orbit.is_none() && unbound_matters {
                self.out.skip(body.id);
            }
            self.companion_in_triple(j, host);
            return;
        }
        match (host, members.as_slice()) {
            (Host::Pair(..), &[a, b]) => self.circumbinary(j, a, b),
            (Host::Body(_), &[h]) => match &orbit {
                Some(el) => self.companions(j, h, el),
                None if unbound_matters => self.out.skip(body.id),
                None => {}
            },
            _ => {}
        }
        if let Some(el) = &orbit {
            self.siblings(j, host, &centre, el);
        }
    }
}

/// La racine, seul corps lié à rien qui n'ait pas d'orbite à juger : le primaire de la région (premier de la liste, CRA
/// § 8), ou le plus lourd des corps liés à rien si le primaire tourne autour d'un autre.
fn root(system: &[SystemBody], hosts: &[Option<Host>]) -> Option<usize> {
    if hosts.first() == Some(&None) {
        return Some(0);
    }
    (0..system.len())
        .filter(|&j| hosts[j].is_none())
        .max_by(|&a, &b| {
            system[a]
                .gm_m3_per_s2
                .total_cmp(&system[b].gm_m3_per_s2)
                .then(system[b].id.cmp(&system[a].id))
        })
}

/// Critères atteints pour toute paire qui contient un astre créé ou modifié. Le premier corps de `system` est le primaire
/// de la région. Fonction pure.
pub fn assess_stability(system: &[SystemBody]) -> Stability {
    let mut assessment = Assessment {
        system,
        hosts: hosts(system),
        out: Stability::default(),
    };
    let root = root(system, &assessment.hosts);
    for j in 0..system.len() {
        assessment.body(j, root);
    }
    let mut out = assessment.out;
    // « Non évaluée » seulement si aucun critère n'est déjà atteint pour ce corps.
    let warnings = &out.warnings;
    out.not_evaluated.retain(|id| {
        !warnings.iter().any(|w| {
            w.bodies.first() == Some(id) || (w.criterion == Criterion::S3 && w.bodies.contains(id))
        })
    });
    out
}
