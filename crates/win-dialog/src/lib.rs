//! Enveloppe FFI Win32 (D33, règle 5 d'ADR-0010) : `MessageBoxW` via `windows-sys` 0.52. `unsafe` permis dans ce
//! crate seulement (validation du `reviewer` en R0, CA-03). L'exécutable produit n'a pas de console : toute erreur
//! de démarrage, et toute sortie `--help` ou erreur de clap, passe par cette boîte de dialogue.
#![deny(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Error,
    Warning,
}

/// Texte UTF-16 terminé par un NUL ; un NUL intérieur est remplacé par un espace (il tronquerait le texte).
fn wide(text: &str) -> Vec<u16> {
    text.chars()
        .map(|c| if c == '\0' { ' ' } else { c })
        .collect::<String>()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

/// Bloquant, sans fenêtre parente ; aucune erreur remontée. Hors Windows : écrit le message sur `stderr`.
#[cfg(windows)]
pub fn show(kind: DialogKind, title: &str, body: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_ICONWARNING, MB_OK, MessageBoxW,
    };
    let icon = match kind {
        DialogKind::Error => MB_ICONERROR,
        DialogKind::Warning => MB_ICONWARNING,
    };
    let (title, body) = (wide(title), wide(body));
    #[allow(unsafe_code)]
    // SAFETY: `body` et `title` sont des tampons UTF-16 terminés par NUL, vivants pendant tout l'appel ; le handle
    // de fenêtre parente nul est permis par `MessageBoxW` ; l'appel ne conserve aucun pointeur après son retour.
    unsafe {
        MessageBoxW(0, body.as_ptr(), title.as_ptr(), MB_OK | icon);
    }
}

/// Hors Windows : écrit le message sur `stderr`.
#[cfg(not(windows))]
pub fn show(_kind: DialogKind, title: &str, body: &str) {
    eprintln!("{title}\n{body}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_text_is_nul_terminated_and_has_no_inner_nul() {
        let w = wide("a\0é");
        assert_eq!(w, vec![u16::from(b'a'), u16::from(b' '), 0x00e9, 0]);
        assert_eq!(wide(""), vec![0]);
    }

    #[test]
    fn non_bmp_characters_become_surrogate_pairs() {
        assert_eq!(wide("😀"), vec![0xd83d, 0xde00, 0]);
    }
}
