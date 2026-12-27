//! « Quand » d'un événement (plan U3 § 2.4, EF-14, décision D76) : maintenant ou à une date, et la suite de commandes
//! qui en découle. Le choix de la politique de « maintenant » est une fonction pure : passer d'une option à l'autre ne
//! change qu'une constante ([`NOW_POLICY`]).

use crate::command::UiCommand;
use crate::events_view::DateInput;
use crate::ui::UiView;

use super::refusal::{Field, FormRefusal, Reason};

/// Que veut dire « maintenant » quand le temps défile (plan U3, question Q3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NowPolicy {
    /// Option A : `SubmitNow`, à l'instant du monde (ADR-0022 point 5).
    WorldInstant,
    /// Option B : pause, envoi, reprise à la validation.
    PauseSendResume,
    /// Option C (D76) : pause pendant la saisie, l'envoi tombe exactement à la date affichée.
    PauseWhileEditing,
}

/// Politique retenue : D76.
pub const NOW_POLICY: NowPolicy = NowPolicy::PauseWhileEditing;

/// État du temps au moment de l'envoi.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PauseInfo {
    /// Le temps défile.
    pub running: bool,
    /// C'est ce formulaire qui a mis le temps en pause (reprise à la validation ou à la fermeture). Faux alors que le
    /// temps défile : l'utilisateur l'a relancé, l'envoi « maintenant » le fige le temps de l'envoi.
    pub paused_by_form: bool,
}

/// Choix de l'utilisateur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WhenMode {
    #[default]
    Now,
    Date,
}

/// Champ « Quand » d'un formulaire.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WhenState {
    pub mode: WhenMode,
    /// Date UTC saisie (`AAAA-MM-JJ hh:mm:ss`), lue par `UiView::tdb_of_text`.
    pub text: String,
}

/// Instant de l'événement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Timing {
    Now,
    At(f64),
}

/// Événement prêt à partir : type, charge utile, instant.
#[derive(Debug, Clone, PartialEq)]
pub struct Submission {
    pub kind: &'static str,
    pub payload: serde_json::Value,
    pub timing: Timing,
}

impl Submission {
    /// Commandes à émettre selon la politique et l'état du temps.
    pub fn into_commands(self, policy: NowPolicy, pause: PauseInfo) -> Vec<UiCommand> {
        match self.timing {
            Timing::Now => now_commands(policy, pause, self.kind, self.payload),
            Timing::At(epoch_tdb_s) => {
                let mut commands = vec![UiCommand::Submit {
                    kind: self.kind.to_owned(),
                    epoch_tdb_s,
                    payload: self.payload,
                }];
                if pause.paused_by_form {
                    commands.push(UiCommand::Pause(false));
                }
                commands
            }
        }
    }
}

/// Commandes d'un événement « maintenant » selon la politique (plan U3 § 2.4).
pub fn now_commands(
    policy: NowPolicy,
    pause: PauseInfo,
    kind: &str,
    payload: serde_json::Value,
) -> Vec<UiCommand> {
    let submit = UiCommand::SubmitNow {
        kind: kind.to_owned(),
        payload,
    };
    match policy {
        NowPolicy::WorldInstant => vec![submit],
        NowPolicy::PauseSendResume if pause.running => {
            vec![UiCommand::Pause(true), submit, UiCommand::Pause(false)]
        }
        NowPolicy::PauseSendResume => vec![submit],
        NowPolicy::PauseWhileEditing if pause.paused_by_form => {
            vec![submit, UiCommand::Pause(false)]
        }
        // L'utilisateur a relancé le temps pendant la saisie : on le fige autour de l'envoi. Cela ne vaut que pour un
        // événement sans état embarqué (masse, rayon, suppression, fidélité) : l'hôte fige l'horloge à la date présentée
        // à l'arrivée de la commande, au moins une image après la vue d'où viennent les composantes inchangées. Un
        // événement qui embarque une position, une vitesse ou un tir visé est donc refusé en marche (`require_paused`).
        NowPolicy::PauseWhileEditing if pause.running => {
            vec![UiCommand::Pause(true), submit, UiCommand::Pause(false)]
        }
        NowPolicy::PauseWhileEditing => vec![submit],
    }
}

/// Pas d'écriture de la date préremplie (`utc_text`, microseconde).
const PREFILL_ROUNDING_S: f64 = 1.0e-6;

fn refuse(reason: Reason) -> FormRefusal {
    FormRefusal::new(Field::Date, reason)
}

/// Instant choisi. Une date vient de `UiView::tdb_of_text` (mêmes règles que `JumpUtc`) ; une date antérieure à la date
/// affichée est refusée, la date affichée elle-même est admise.
pub fn resolve(state: &WhenState, view: &UiView<'_>) -> Result<Timing, FormRefusal> {
    match state.mode {
        WhenMode::Now => Ok(Timing::Now),
        WhenMode::Date => match (view.tdb_of_text)(state.text.trim()) {
            DateInput::Tdb(t) if !t.is_finite() => Err(refuse(Reason::DateFormat)),
            // La date préremplie est arrondie à la microseconde : c'est la date affichée, pas une date passée.
            DateInput::Tdb(t) if t < view.t_tdb_s && view.t_tdb_s - t <= PREFILL_ROUNDING_S => {
                Ok(Timing::At(view.t_tdb_s))
            }
            DateInput::Tdb(t) if t < view.t_tdb_s => Err(refuse(Reason::DatePast)),
            DateInput::Tdb(t) => Ok(Timing::At(t)),
            DateInput::Format | DateInput::Invalid => Err(refuse(Reason::DateFormat)),
            DateInput::BeyondLimit => Err(refuse(Reason::BeyondLimit)),
            DateInput::OutOfRange { min, max } => Err(refuse(Reason::DateOutOfRange {
                date: state.text.trim().to_owned(),
                min,
                max,
            })),
        },
    }
}

/// Un événement « maintenant » qui embarque un état (position ou vitesse modifiée, tir visé) n'est admis que temps en
/// pause : l'état vient de la vue présentée, l'événement tombe à la date de l'hôte à l'arrivée de la commande, et en
/// marche les deux s'écartent (revue U3, seconde relecture B1).
pub fn require_paused(timing: Timing, view: &UiView<'_>) -> Result<(), FormRefusal> {
    if timing == Timing::Now && !view.paused {
        return Err(FormRefusal::new(Field::Form, Reason::PauseForState));
    }
    Ok(())
}

/// Départ d'un tir visé : la date de l'événement (la date affichée pour « maintenant »).
pub fn departure_tdb_s(timing: Timing, view: &UiView<'_>) -> f64 {
    match timing {
        Timing::Now => view.t_tdb_s,
        Timing::At(t) => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_retained_policy_is_d76() {
        assert_eq!(NOW_POLICY, NowPolicy::PauseWhileEditing);
    }
}
