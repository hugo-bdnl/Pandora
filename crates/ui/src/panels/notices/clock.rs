//! Horloge des notices `Info` du bandeau : elles se ferment seules.

use crate::ui::{HostNoticeView, NoticeSeverity};

use super::NoticeRow;

/// Durée d'affichage d'une notice `Info`, secondes réelles : au-delà, elle se ferme seule. Les avertissements et les
/// erreurs restent jusqu'à fermeture par l'utilisateur (rien n'est écrit au plan U2 ni U3 : valeur de l'orchestrateur).
pub const INFO_LIFETIME_S: f64 = 8.0;

/// Instant (horloge de l'interface, s) où chaque notice `Info` est apparue dans le bandeau. Valeur remplacée à chaque
/// image, jamais mutée : `advanced` rend le nouvel état et les notices échues.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InfoClock {
    first_shown: Vec<(HostNoticeView, f64)>,
}

/// Rapport d'impact ou de système : sa ligne reste jusqu'à fermeture, plus rien d'autre n'annonce l'événement (D172).
fn stays(notice: &HostNoticeView) -> bool {
    notice.report.as_ref().is_some_and(|r| {
        r.system.is_some() || r.title.0 == pandora_i18n::keys::events::REPORT_IMPACT
    })
}

impl InfoClock {
    /// État à l'instant `now_s` pour les lignes affichées `rows` : une notice `Info` nouvellement affichée est datée,
    /// une notice qui n'est plus affichée est oubliée, une notice affichée depuis `INFO_LIFETIME_S` ou plus est rendue
    /// (à fermer). Une notice retenue (rapport en attente de son impact) n'est pas dans `rows` : son délai ne court pas.
    pub fn advanced(&self, rows: &[NoticeRow], now_s: f64) -> (Self, Vec<HostNoticeView>) {
        let mut previous = self.first_shown.clone();
        let mut kept = Vec::new();
        let mut expired = Vec::new();
        let ages = |row: &&NoticeRow| row.severity == NoticeSeverity::Info && !stays(&row.notice);
        for row in rows.iter().filter(ages) {
            for member in &row.members {
                let since = match previous.iter().position(|(n, _)| n == member) {
                    Some(at) => previous.remove(at).1,
                    None => now_s,
                };
                if now_s - since >= INFO_LIFETIME_S {
                    expired.push(member.clone());
                } else {
                    kept.push((member.clone(), since));
                }
            }
        }
        (Self { first_shown: kept }, expired)
    }

    /// Délai avant la prochaine échéance, s ; `None` s'il n'y a aucune notice `Info` à surveiller.
    pub fn next_expiry_in_s(&self, now_s: f64) -> Option<f64> {
        self.first_shown
            .iter()
            .map(|(_, since)| (since + INFO_LIFETIME_S - now_s).max(0.0))
            .min_by(f64::total_cmp)
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use pandora_i18n::keys::ui;
    use pandora_model::MessageKey;

    fn row(severity: NoticeSeverity, id: u64) -> NoticeRow {
        let notice = HostNoticeView {
            key: MessageKey::from_static(ui::NOTICE_EVENT_APPLIED),
            args: vec![("event".to_owned(), id.to_string())],
            severity: severity.clone(),
            report: None,
            event: None,
        };
        NoticeRow {
            notice: notice.clone(),
            members: vec![notice],
            severity,
            severity_label: String::new(),
            text: String::new(),
            detail: None,
            confirm: None,
            report: None,
            goto: None,
            advance: Vec::new(),
        }
    }

    #[test]
    fn an_info_notice_expires_after_eight_seconds_and_a_warning_never() {
        let rows = [
            row(NoticeSeverity::Info, 1),
            row(NoticeSeverity::Warning, 2),
        ];
        let (clock, expired) = InfoClock::default().advanced(&rows, 100.0);
        assert!(expired.is_empty());
        let (clock, expired) = clock.advanced(&rows, 100.0 + INFO_LIFETIME_S - 0.1);
        assert!(expired.is_empty(), "pas encore échue");
        let (clock, expired) = clock.advanced(&rows, 100.0 + INFO_LIFETIME_S);
        assert_eq!(expired, rows[0].members, "seule l'Info échoit");
        // Même une minute plus tard, l'avertissement n'est jamais rendu.
        let (_, expired) = clock.advanced(&rows[1..], 160.0);
        assert!(expired.is_empty());
    }

    #[test]
    fn an_impact_line_stays_until_the_user_closes_it() {
        let mut impact = row(NoticeSeverity::Info, 1);
        impact.notice.report = Some(pandora_events::Report {
            title: pandora_model::MessageKey::from_static(
                pandora_i18n::keys::events::REPORT_IMPACT,
            ),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        });
        impact.members = vec![impact.notice.clone()];
        let rows = [impact];
        let (clock, _) = InfoClock::default().advanced(&rows, 0.0);
        let (_, expired) = clock.advanced(&rows, 600.0);
        assert!(expired.is_empty());
    }

    #[test]
    fn a_held_notice_does_not_age_and_a_gone_notice_is_forgotten() {
        let info = row(NoticeSeverity::Info, 1);
        let (clock, _) = InfoClock::default().advanced(std::slice::from_ref(&info), 0.0);
        // Retenue (absente des lignes) pendant 60 s : son délai ne court pas.
        let (clock, _) = clock.advanced(&[], 60.0);
        assert_eq!(clock.next_expiry_in_s(60.0), None);
        let (_, expired) = clock.advanced(std::slice::from_ref(&info), 61.0);
        assert!(expired.is_empty(), "le délai repart à l'affichage");
    }
}
