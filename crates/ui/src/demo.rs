//! Directeur de la démonstration EF-30 (D83, A-34, U4e) : chargement de la partie de démonstration, vol vers la Lune,
//! tir du météore en direct par le chemin du formulaire (`aimed_shot`), suivi jusqu'à l'impact, rapport. Pur : piloté
//! par la date présentée, les notices et le journal ; toute commande de l'utilisateur l'interrompt.

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{EventId, ObjectId, Selection};

use crate::command::UiCommand;
use crate::event_index::EventIndex;
use crate::panels::event_form::spawn::DEFAULT_AIM_TARGET_NAME;
use crate::panels::event_form::{ImpactWatch, aimed_shot};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// Délai du tir visé, en jours : l'impact tombe 6 h après le tir (D83).
pub const DEMO_IMPACT_DAYS: f64 = 0.25;
/// Repli quand le tir à 6 h est refusé : impact un jour après le tir.
pub const DEMO_FALLBACK_IMPACT_DAYS: f64 = 1.0;
/// Facteur de temps de la croisière (s simulées par seconde murale) : 1 h/s.
pub const CRUISE_WARP_S_PER_S: f64 = 3_600.0;
/// Facteur de temps de l'approche finale : 1 min/s.
pub const FINAL_WARP_S_PER_S: f64 = 60.0;
/// Le ralentissement part quand l'impact est à moins de ce délai (s simulées). L'hôte calcule le monde en avance de
/// 0,25 s murales (900 s à 1 h/s) et ramène l'horloge à la date de l'impact dès que le monde l'a franchi : un délai
/// plus court que cette avance laisse l'horloge sauter l'approche finale (mesuré en U4e). Marge comprise : 20 min.
pub const FINAL_LEAD_S: f64 = 1_200.0;
/// Le tir part au plus tard après ce délai de vol (s murales) si la caméra n'annonce pas son arrivée.
pub const ARRIVAL_GUARD_S: f64 = 8.0;
/// Attente du rapport ouvert après l'impact (s murales) ; passé ce délai la démonstration se termine sans lui.
pub const REPORT_GUARD_S: f64 = 20.0;

/// Tir en cours.
#[derive(Debug, Clone, PartialEq)]
struct Shot {
    /// Nom du corps créé (celui du formulaire) : relie le tir au journal et à la vue.
    name: String,
    impact_tdb_s: f64,
    /// Le repli à un jour est déjà parti.
    fallback: bool,
}

/// Étape de la démonstration (§ 2.5 du plan U4).
#[derive(Debug, Clone, PartialEq)]
enum Stage {
    /// Partie de démonstration demandée à l'hôte (`PlayDemo`) : attente de `GameLoaded`.
    Loading,
    /// Vol de la caméra vers la Lune.
    Flying { moon: ObjectId, waited_s: f64 },
    /// Tir envoyé (en pause) : attente de l'événement au journal.
    Shot(Shot),
    /// Le météore vole à 1 h/s. `select` : nom du corps créé, sélectionné dès qu'il paraît dans la vue (l'hôte ne le
    /// publie qu'une fois le temps reparti).
    Cruise {
        impact_tdb_s: f64,
        select: Option<String>,
    },
    /// Approche finale à 1 min/s, puis impact et rapport.
    Final { impact_tdb_s: f64, waited_s: f64 },
}

/// Directeur de démonstration : valeur remplacée à chaque image, jamais mutée en place.
#[derive(Debug, Clone, PartialEq)]
pub struct DemoDirector {
    stage: Stage,
    /// Notices de l'image précédente ; `None` avant la première image (les notices déjà au bandeau n'ont rien à voir).
    known: Option<Vec<HostNoticeView>>,
    /// `FileView::refused_ops` de l'image précédente : l'écart de cette image compte les refus de fichier arrivés
    /// avec les notices fraîches, qui ne sont pas ceux du tir.
    known_file_refusals: Option<u64>,
}

/// Ce que le directeur lit à chaque image.
pub struct DemoInput<'a> {
    /// Date présentée (TDB, s).
    pub t_tdb_s: f64,
    pub view: &'a UiView<'a>,
    pub notices: &'a [HostNoticeView],
    pub index: &'a EventIndex,
    /// Objet atteint par la caméra à cette image.
    pub camera_arrived: Option<ObjectId>,
    /// Durée murale de l'image (s).
    pub wall_dt_s: f64,
    /// Catalogue : nom par défaut du corps créé, comme le formulaire.
    pub catalog: &'a Catalog,
    /// Rapport d'événement dont la fenêtre est ouverte.
    pub report_open: Option<EventId>,
}

/// Notices arrivées depuis `prev` : `cur` est `prev` amputé de sa tête (le produit garde les plus récentes) puis
/// prolongé. Le plus petit nombre de notices écartées qui s'accorde l'emporte ; deux listes égales : rien de nouveau.
pub(crate) fn fresh_notices<'a>(
    prev: &[HostNoticeView],
    cur: &'a [HostNoticeView],
) -> &'a [HostNoticeView] {
    (0..=prev.len())
        .map(|dropped| &prev[dropped..])
        .find(|kept| cur.len() >= kept.len() && cur[..kept.len()] == **kept)
        .map_or(cur, |kept| &cur[kept.len()..])
}

fn is_game_loaded(notice: &HostNoticeView) -> bool {
    notice.key.0 == ui::NOTICE_GAME_LOADED
}

/// Refus de l'hôte (`Rejected`) ou échec : avertissement ou erreur sans événement ni rapport, hors chargement réussi.
fn is_refusal(notice: &HostNoticeView) -> bool {
    notice.severity != NoticeSeverity::Info
        && notice.event.is_none()
        && notice.report.is_none()
        && !is_game_loaded(notice)
}

fn moon_of(view: &UiView<'_>) -> Option<ObjectId> {
    view.objects
        .iter()
        .find(|o| o.name == DEFAULT_AIM_TARGET_NAME)
        .map(|o| o.id)
}

/// Le tir `shot` est-il au journal ? Même nom, même date d'impact au bit près.
fn is_journaled(shot: &Shot, index: &EventIndex) -> bool {
    index.user_spawns(&shot.name).iter().any(|(_, id)| {
        index
            .get(*id)
            .and_then(|facts| facts.impact_epoch_tdb_s)
            .is_some_and(|epoch| epoch.to_bits() == shot.impact_tdb_s.to_bits())
    })
}

/// Corps créé nommé `name` (le plus récent).
fn created_of(view: &UiView<'_>, name: &str) -> Option<ObjectId> {
    view.objects
        .iter()
        .filter(|o| o.name == name)
        .map(|o| o.id)
        .max()
}

/// Résultat d'une étape : prochaine étape (`None` : fin), commandes, surveillance d'impact.
type Advance = (Option<Stage>, Vec<UiCommand>, Option<ImpactWatch>);

const END: Advance = (None, Vec::new(), None);

/// Tire par le chemin du formulaire. Un refus local du tir à 6 h essaie le repli ; un refus du repli arrête tout.
fn fire(input: &DemoInput<'_>, moon: ObjectId, fallback: bool) -> Advance {
    let days = if fallback {
        DEMO_FALLBACK_IMPACT_DAYS
    } else {
        DEMO_IMPACT_DAYS
    };
    match aimed_shot(input.view, input.catalog, moon, days) {
        Ok((command, watch)) => match watch.impact_epoch_tdb_s {
            Some(impact_tdb_s) => (
                Some(Stage::Shot(Shot {
                    name: watch.name.clone(),
                    impact_tdb_s,
                    fallback,
                })),
                vec![command],
                Some(watch),
            ),
            None => END,
        },
        Err(_) if !fallback => fire(input, moon, true),
        Err(_) => END,
    }
}

/// Refus du tir : les refus frais, moins ceux que `app` attribue à une opération de fichier (`foreign`). Le tir n'est
/// refusé que si un refus reste, donc si l'hôte a refusé autre chose qu'un fichier.
fn shot_refused(fresh: &[HostNoticeView], foreign: u64) -> bool {
    let refusals = fresh.iter().filter(|n| is_refusal(n)).count() as u64;
    refusals > foreign
}

fn after_shot(
    shot: Shot,
    input: &DemoInput<'_>,
    fresh: &[HostNoticeView],
    foreign: u64,
) -> Advance {
    if is_journaled(&shot, input.index) {
        // Événement au journal : le temps repart ; le corps créé sera sélectionné quand il paraîtra.
        return (
            Some(Stage::Cruise {
                impact_tdb_s: shot.impact_tdb_s,
                select: Some(shot.name),
            }),
            vec![
                UiCommand::SetWarp(CRUISE_WARP_S_PER_S),
                UiCommand::Pause(false),
            ],
            None,
        );
    }
    if !shot_refused(fresh, foreign) {
        return (Some(Stage::Shot(shot)), Vec::new(), None);
    }
    match moon_of(input.view) {
        Some(moon) if !shot.fallback => fire(input, moon, true),
        _ => END,
    }
}

fn cruise(impact_tdb_s: f64, select: Option<String>, input: &DemoInput<'_>) -> Advance {
    let created = select
        .as_deref()
        .and_then(|name| created_of(input.view, name));
    let mut commands: Vec<UiCommand> = created
        .map(|id| UiCommand::Select(Some(Selection::Object(id))))
        .into_iter()
        .collect();
    if input.t_tdb_s >= impact_tdb_s - FINAL_LEAD_S {
        commands.push(UiCommand::SetWarp(FINAL_WARP_S_PER_S));
        let stage = Stage::Final {
            impact_tdb_s,
            waited_s: 0.0,
        };
        return (Some(stage), commands, None);
    }
    let select = select.filter(|_| created.is_none());
    (
        Some(Stage::Cruise {
            impact_tdb_s,
            select,
        }),
        commands,
        None,
    )
}

fn after_final(impact_tdb_s: f64, waited_s: f64, input: &DemoInput<'_>) -> Advance {
    let waited_s = if input.t_tdb_s >= impact_tdb_s {
        waited_s + input.wall_dt_s
    } else {
        waited_s
    };
    if input.report_open.is_none() && waited_s < REPORT_GUARD_S {
        return (
            Some(Stage::Final {
                impact_tdb_s,
                waited_s,
            }),
            Vec::new(),
            None,
        );
    }
    let end = moon_of(input.view)
        .map(|moon| UiCommand::Select(Some(Selection::Object(moon))))
        .into_iter()
        .collect();
    (None, end, None)
}

fn advance(stage: Stage, input: &DemoInput<'_>, fresh: &[HostNoticeView], foreign: u64) -> Advance {
    match stage {
        Stage::Loading if fresh.iter().any(is_game_loaded) => match moon_of(input.view) {
            Some(moon) => (
                Some(Stage::Flying {
                    moon,
                    waited_s: 0.0,
                }),
                vec![UiCommand::Select(None), UiCommand::FlyTo(moon)],
                None,
            ),
            None => END,
        },
        Stage::Loading if fresh.iter().any(is_refusal) => END,
        Stage::Loading => (Some(stage), Vec::new(), None),
        Stage::Flying { moon, waited_s } => {
            let waited_s = waited_s + input.wall_dt_s;
            if input.camera_arrived == Some(moon) || waited_s >= ARRIVAL_GUARD_S {
                fire(input, moon, false)
            } else {
                (Some(Stage::Flying { moon, waited_s }), Vec::new(), None)
            }
        }
        Stage::Shot(shot) => after_shot(shot, input, fresh, foreign),
        Stage::Cruise {
            impact_tdb_s,
            select,
        } => cruise(impact_tdb_s, select, input),
        Stage::Final {
            impact_tdb_s,
            waited_s,
        } => after_final(impact_tdb_s, waited_s, input),
    }
}

impl DemoDirector {
    /// Directeur au premier instant, juste après `PlayDemo`.
    pub fn started() -> Self {
        Self {
            stage: Stage::Loading,
            known: None,
            known_file_refusals: None,
        }
    }

    /// Date de l'impact dont la démonstration attend le bilan : l'interface en ouvre alors le rapport.
    pub fn awaited_impact_tdb_s(&self) -> Option<f64> {
        match self.stage {
            Stage::Final { impact_tdb_s, .. } => Some(impact_tdb_s),
            _ => None,
        }
    }

    /// Une image : le directeur suivant (`None` : démonstration terminée), les commandes à émettre et la surveillance
    /// d'impact à ajouter au formulaire. Les événements de l'hôte se lisent dans les notices arrivées depuis l'image
    /// précédente et dans le journal.
    pub fn step(
        self,
        input: &DemoInput<'_>,
    ) -> (Option<Self>, Vec<UiCommand>, Option<ImpactWatch>) {
        let fresh = self
            .known
            .as_deref()
            .map_or(&[][..], |known| fresh_notices(known, input.notices));
        let refused_ops = input.view.file.refused_ops;
        let foreign = self
            .known_file_refusals
            .map_or(0, |known| refused_ops.saturating_sub(known));
        let (stage, commands, watch) = advance(self.stage, input, fresh, foreign);
        let next = stage.map(|stage| Self {
            stage,
            known: Some(input.notices.to_vec()),
            known_file_refusals: Some(refused_ops),
        });
        (next, commands, watch)
    }

    /// Une commande de l'utilisateur interrompt-elle la démonstration ? Le temps, la caméra, les événements et les
    /// commandes de fichier, oui (§ 2.5) ; la langue, la sélection et l'exposition, non.
    pub fn interrupted_by(commands: &[UiCommand]) -> bool {
        commands.iter().any(|c| {
            matches!(
                c,
                UiCommand::SetWarp(_)
                    | UiCommand::Pause(_)
                    | UiCommand::JumpUtc(_)
                    | UiCommand::JumpUtcConfirmed(_)
                    | UiCommand::Rewind(_)
                    | UiCommand::Advance { .. }
                    | UiCommand::ReturnTo(_)
                    | UiCommand::Submit { .. }
                    | UiCommand::SubmitNow { .. }
                    | UiCommand::Cancel(_)
                    | UiCommand::FlyTo(_)
                    | UiCommand::FrameVisitor(_)
                    | UiCommand::SetCameraMode(_)
                    | UiCommand::SaveGame
                    | UiCommand::LoadGame
                    | UiCommand::ExportScenario
                    | UiCommand::ImportScenario
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_camera_event_and_file_commands_interrupt_the_demo() {
        for c in [
            UiCommand::Pause(true),
            UiCommand::SetWarp(60.0),
            UiCommand::Rewind(0.0),
            UiCommand::FlyTo(ObjectId(4)),
            UiCommand::LoadGame,
            UiCommand::ImportScenario,
            UiCommand::SaveGame,
            UiCommand::ExportScenario,
        ] {
            assert!(
                DemoDirector::interrupted_by(std::slice::from_ref(&c)),
                "{c:?}"
            );
        }
    }

    #[test]
    fn language_selection_and_exposure_do_not_interrupt_the_demo() {
        for c in [
            UiCommand::SetLang(pandora_i18n::Lang::Fr),
            UiCommand::Select(None),
            UiCommand::SetExposureBias(0.5),
            UiCommand::PlayDemo,
        ] {
            assert!(
                !DemoDirector::interrupted_by(std::slice::from_ref(&c)),
                "{c:?}"
            );
        }
        assert!(!DemoDirector::interrupted_by(&[]));
    }

    fn notice(tag: &'static str) -> HostNoticeView {
        HostNoticeView {
            key: pandora_model::MessageKey::from_static(tag),
            args: Vec::new(),
            severity: NoticeSeverity::Info,
            report: None,
            event: None,
        }
    }

    #[test]
    fn fresh_notices_follow_the_bounded_bandeau() {
        let (a, b, c, d) = (notice("a"), notice("b"), notice("c"), notice("d"));
        // Rien de nouveau.
        assert!(fresh_notices(&[a.clone(), b.clone()], &[a.clone(), b.clone()]).is_empty());
        // Ajout simple.
        assert_eq!(
            fresh_notices(std::slice::from_ref(&a), &[a.clone(), b.clone()]),
            std::slice::from_ref(&b)
        );
        // Bandeau plein : la tête est écartée.
        assert_eq!(
            fresh_notices(
                &[a.clone(), b.clone(), c.clone()],
                &[b.clone(), c.clone(), d.clone()]
            ),
            std::slice::from_ref(&d)
        );
        // Premier appel : tout est nouveau.
        assert_eq!(
            fresh_notices(&[], std::slice::from_ref(&a)),
            std::slice::from_ref(&a)
        );
    }
}
