//! Binaire `pandora` (produit, sans console).
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use std::any::Any;
use std::io::Write as _;
use std::panic::PanicHookInfo;

use pandora_win_dialog::DialogKind;

/// Titre de la boîte de dialogue d'une panique.
const PANIC_TITLE: &str = "Pandora : erreur interne";

/// Texte d'une panique : message (charge utile `&str` ou `String`) et emplacement `fichier:ligne` s'il est connu.
fn describe_panic(payload: &dyn Any, location: Option<(&str, u32)>) -> String {
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("panique sans message");
    match location {
        Some((file, line)) => format!("{message}\n\n({file}:{line})"),
        None => message.to_owned(),
    }
}

/// L'exécutable n'a pas de console : une panique (sur n'importe quel fil) serait invisible. Le message passe par la
/// boîte de dialogue Win32 de `win_dialog`, puis le processus se termine normalement (code de panique de Rust).
fn show_panic(info: &PanicHookInfo<'_>) {
    let location = info.location().map(|l| (l.file(), l.line()));
    let text = describe_panic(info.payload(), location);
    // Avant la boîte, qui attend l'utilisateur.
    pandora_app::phase_log::journal_incident("panic", &text);
    let _ = writeln!(std::io::stderr(), "panique : {text}");
    pandora_win_dialog::show(DialogKind::Error, PANIC_TITLE, &text);
}

fn main() -> std::process::ExitCode {
    std::panic::set_hook(Box::new(show_panic));
    pandora_app::run(pandora_app::cli::parse_from_env(), None)
}

#[cfg(test)]
mod tests {
    use super::describe_panic;

    #[test]
    fn str_and_string_payloads_are_shown_with_their_location() {
        assert_eq!(
            describe_panic(&"boum", Some(("a.rs", 3))),
            "boum\n\n(a.rs:3)"
        );
        assert_eq!(
            describe_panic(&String::from("pam"), Some(("b.rs", 7))),
            "pam\n\n(b.rs:7)"
        );
    }

    #[test]
    fn unknown_payloads_and_locations_have_a_fallback() {
        assert_eq!(describe_panic(&42_u8, None), "panique sans message");
    }
}
