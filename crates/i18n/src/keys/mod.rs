//! Clés de messages : un module par producteur (un seul propriétaire par fichier), `ALL` les concatène à la
//! compilation. Une clé = une `pub const X: &str` dans le module du producteur + son entrée dans `ALL` du module.

pub mod aid;
pub mod bodies;
pub mod coords;
pub mod creator;
pub mod data;
pub mod disruption;
pub mod events;
pub mod impact;
pub mod model;
pub mod render;
pub mod save;
pub mod scenario;
pub mod sim;
pub mod supernova;
pub mod system;
pub mod time;
pub mod ui;
pub mod visitor;
pub mod world;

const PARTS: &[&[&str]] = &[
    aid::ALL,
    bodies::ALL,
    coords::ALL,
    creator::ALL,
    data::ALL,
    disruption::ALL,
    events::ALL,
    impact::ALL,
    model::ALL,
    render::ALL,
    save::ALL,
    scenario::ALL,
    sim::ALL,
    supernova::ALL,
    system::ALL,
    time::ALL,
    ui::ALL,
    visitor::ALL,
    world::ALL,
];

const fn total(parts: &[&[&str]]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < parts.len() {
        n += parts[i].len();
        i += 1;
    }
    n
}

const N: usize = total(PARTS);

const fn flatten(parts: &[&[&'static str]]) -> [&'static str; N] {
    let mut out = [""; N];
    let (mut k, mut i) = (0, 0);
    while i < parts.len() {
        let mut j = 0;
        while j < parts[i].len() {
            out[k] = parts[i][j];
            k += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

/// Toutes les clés connues (validation des `MessageKey` lues d'un fichier, test de parité EF-33).
pub const ALL: &[&str] = &flatten(PARTS);

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
