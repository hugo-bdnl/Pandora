//! Avertissements de stabilité S-1 à S-7 (CRA § 6, EF-50 (1)) sur les éléments osculateurs à `t_e`. Jamais bloquants ;
//! l'absence d'avertissement ne veut pas dire « stable ».
//!
//! Sources : [BG06] Barnes, Greenberg 2006 éq. 2 (S-3) ; [RF20] Rosario-Franco et al. 2020 (S-4) ; Domingos et al. 2006 via
//! Cuntz et al. 2013 (S-5) ; [HW99] Holman, Wiegert 1999 éq. 1 et 3 (S-6, S-7) ; S-2 : règle R-1 d'`impacts.md`.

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

/// Excentricité maximale de la paire pour S-6 et pour S-7.
const S6_E_MAX: f64 = 0.8;
const S7_E_MAX: f64 = 0.7;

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

/// Résultat : avertissements, et astres dont la stabilité n'est pas évaluée (TX-08 : excentricité hors du domaine ou
/// orbite non liée).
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
    [
        r[1] * v[2] - r[2] * v[1],
        r[2] * v[0] - r[0] * v[2],
        r[0] * v[1] - r[1] * v[0],
    ]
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
    fn index(&self, id: ObjectId) -> Option<usize> {
        self.system.iter().position(|b| b.id == id)
    }

    /// Fraction de masse de `b` face à `host`.
    fn fraction(&self, b: usize, host: usize) -> f64 {
        let (mb, mh) = (self.system[b].gm_m3_per_s2, self.system[host].gm_m3_per_s2);
        mb / (mh + mb)
    }

    /// S-4 à S-7 : le corps léger `j`, d'orbite `el` autour de `h`, face aux compagnons de `h`.
    fn companions(&mut self, j: usize, h: usize, el: &ConicElements) {
        let system = self.system;
        let (body, host) = (&system[j], &system[h]);
        for (c, other) in system.iter().enumerate() {
            let is_companion = c != j
                && c != h
                && (self.hosts[c] == Some(Host::Body(host.id))
                    || self.hosts[h] == Some(Host::Body(other.id)));
            let mu = self.fraction(c, h);
            if !is_companion
                || mu < COMPANION_MIN_FRACTION
                || !(body.changed || host.changed || other.changed)
            {
                continue;
            }
            let (host_centre, other_centre) = (centre_of_body(host), centre_of_body(other));
            let Some(binary) = elements(&host_centre, &other_centre) else {
                if other.changed {
                    self.out.skip(body.id);
                }
                continue;
            };
            if mu > COMPANION_MAX_FRACTION {
                // L'hôte est la planète, le compagnon son étoile.
                let hill =
                    binary.a_m * det_math::cbrt(host.gm_m3_per_s2 / (3.0 * other.gm_m3_per_s2));
                let prograde = dot(
                    orbit_normal(&centre_of_body(body), &host_centre),
                    orbit_normal(&host_centre, &other_centre),
                ) > 0.0;
                let (criterion, fraction) = if prograde {
                    (Criterion::S4, s4_prograde_fraction(binary.e, el.e))
                } else {
                    (Criterion::S5, s5_retrograde_fraction(binary.e, el.e))
                };
                if el.a_m > fraction * hill {
                    self.out.warn(criterion, &[body.id, host.id]);
                }
                continue;
            }
            let separation = norm(sub(host.state.position_m, other.state.position_m));
            let beyond =
                |b: &SystemBody| norm(sub(body.state.position_m, b.state.position_m)) > separation;
            if beyond(host) && beyond(other) {
                // Une étoile posée à l'intérieur de l'orbite : le corps entoure désormais la paire.
                let smallest = mu.min(1.0 - mu);
                if binary.e > S7_E_MAX {
                    self.out.skip(body.id);
                } else if el.a_m < s7_limit_m(binary.a_m, smallest, binary.e) {
                    self.out.warn(Criterion::S7, &[body.id, host.id, other.id]);
                }
            } else if binary.e > S6_E_MAX {
                self.out.skip(body.id);
            } else if el.a_m > s6_limit_m(binary.a_m, mu, binary.e) {
                self.out.warn(Criterion::S6, &[body.id, other.id]);
            }
        }
    }

    /// S-7 : le corps `j` déjà reconnu (ou déclaré) autour de la paire `(a, b)`.
    fn circumbinary(&mut self, j: usize, a: usize, b: usize, el: &ConicElements) {
        let system = self.system;
        let (body, first, second) = (&system[j], &system[a], &system[b]);
        if !(body.changed || first.changed || second.changed) {
            return;
        }
        let Some(binary) = elements(&centre_of_body(first), &centre_of_body(second)) else {
            self.out.skip(body.id);
            return;
        };
        let mu = self.fraction(a, b).min(self.fraction(b, a));
        if binary.e > S7_E_MAX {
            self.out.skip(body.id);
        } else if el.a_m < s7_limit_m(binary.a_m, mu, binary.e) {
            self.out
                .warn(Criterion::S7, &[body.id, first.id, second.id]);
        }
    }

    /// S-3 entre `j` et les corps légers suivants de même centre.
    fn siblings(&mut self, j: usize, host: Host, centre: &Centre, el: &ConicElements) {
        let system = self.system;
        let body = &system[j];
        let host_changed = match host {
            Host::Body(id) => self.index(id).is_some_and(|h| system[h].changed),
            Host::Pair(..) => false,
        };
        for (k, other) in system.iter().enumerate().skip(j + 1) {
            if self.hosts[k] != Some(host)
                || other.gm_m3_per_s2 / (centre.gm_m3_per_s2 + other.gm_m3_per_s2)
                    >= COMPANION_MIN_FRACTION
                || !(body.changed || other.changed || host_changed)
            {
                continue;
            }
            let Some(second) = elements(&centre_of_body(other), centre) else {
                continue;
            };
            let (p_over_a, crit) = s3_hill_pair(
                centre.gm_m3_per_s2,
                (body.gm_m3_per_s2, el.a_m, el.e),
                (other.gm_m3_per_s2, second.a_m, second.e),
            );
            if p_over_a <= crit {
                self.out.warn(Criterion::S3, &[body.id, other.id]);
            }
        }
    }

    fn body(&mut self, j: usize, alone_at_the_top: impl Fn(&SystemBody) -> bool) {
        let system = self.system;
        let body = &system[j];
        let Some(host) = self.hosts[j] else {
            // Racine unique et la plus lourde : rien à juger. Sinon, lié à rien : non évalué.
            if body.changed && !alone_at_the_top(body) {
                self.out.skip(body.id);
            }
            return;
        };
        let Some(centre) = centre_of(system, host) else {
            return;
        };
        let single = match host {
            Host::Body(id) => self.index(id),
            Host::Pair(..) => None,
        };
        if let Some(h) = single
            && (body.changed || system[h].changed)
        {
            contact_and_roche(&mut self.out, body, &system[h]);
        }
        // Un compagnon (10 % ou plus) n'est pas une « planète » : S-3 à S-7 ne le jugent pas.
        if body.gm_m3_per_s2 / (centre.gm_m3_per_s2 + body.gm_m3_per_s2) >= COMPANION_MIN_FRACTION {
            return;
        }
        let Some(el) = elements(&centre_of_body(body), &centre) else {
            if body.changed {
                self.out.skip(body.id);
            }
            return;
        };
        match (single, host) {
            (Some(h), _) => self.companions(j, h, &el),
            (None, Host::Pair(a, b)) => {
                if let (Some(a), Some(b)) = (self.index(a), self.index(b)) {
                    self.circumbinary(j, a, b, &el);
                }
            }
            (None, Host::Body(_)) => {}
        }
        self.siblings(j, host, &centre, &el);
    }
}

/// Critères atteints pour toute paire qui contient un astre créé ou modifié. Fonction pure.
pub fn assess_stability(system: &[SystemBody]) -> Stability {
    let heaviest = system.iter().fold(0.0_f64, |m, b| m.max(b.gm_m3_per_s2));
    let mut assessment = Assessment {
        system,
        hosts: hosts(system),
        out: Stability::default(),
    };
    let roots = assessment.hosts.iter().filter(|h| h.is_none()).count();
    for j in 0..system.len() {
        assessment.body(j, |b| roots == 1 && b.gm_m3_per_s2 >= heaviest);
    }
    assessment.out
}
