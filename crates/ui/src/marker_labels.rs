//! Libellés des marqueurs EF-11 (lot 3c d'E1.2, CA-133) : le nom de chaque corps dessiné comme marqueur, peint par egui.
//!
//! Deux parties. (1) Une mise en page PURE (`layout`) : un libellé par marqueur, à droite du glyphe ; les marqueurs dont les
//! libellés se chevaucheraient forment un groupe, affiché par UN libellé « Corps principal +N » ; la mise en page garantit
//! qu'aucun couple de libellés affichés ne se chevauche (point fixe : deux groupes dont les libellés se touchent fusionnent).
//! (2) Le dessin et les clics (`show`) : un clic sur un libellé simple sélectionne le corps ; un clic sur un groupe ouvre la
//! liste de ses corps, un clic dans la liste sélectionne : deux clics au plus pour toute lune.
//!
//! Hystérésis : deux libellés qui se touchent fusionnent dès que leur écart est inférieur à `merge_gap` ; un couple déjà
//! fusionné à l'image précédente ne se sépare que lorsque l'écart dépasse `split_gap` (> `merge_gap`). Sans cette marge,
//! un écart oscillant autour du seuil ferait basculer le libellé d'une image à l'autre.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Pos2, Rect, Vec2};
use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{DynamicsRole, ObjectId, PropertyKey, Selection, keys};

use crate::command::UiCommand;
use crate::names::display_name;
use crate::ui::UiView;

/// Un marqueur que l'hôte dessine (EF-11) : devant la caméra, sous 2 px, non caché par un disque. `px` : pixels physiques
/// de la fenêtre, origine en haut à gauche (comme `render::markers::project_to_px`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerAnchor {
    pub id: ObjectId,
    pub px: [f32; 2],
}

/// Un libellé candidat : ancre (points egui), nom affiché et rang pour le choix du corps principal.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelItem {
    pub id: ObjectId,
    pub anchor: Pos2,
    pub name: String,
    /// Rang pour le corps principal d'un groupe : la planète du système, sinon le plus massif (voir `BodyRank`).
    pub rank: BodyRank,
    pub gm_m3_per_s2: f64,
}

/// Rang d'un corps dans un groupe : une planète avant tout autre corps, une lune après tous les autres. Ainsi « Soleil +6 »
/// n'apparaît jamais pour un groupe qui contient Jupiter, et un groupe de lunes seules prend la plus massive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BodyRank {
    Planet,
    Other,
    Moon,
}

impl BodyRank {
    /// Rang d'une catégorie (`planet`, `moon`, sinon autre : étoile, planète naine, astéroïde...).
    pub fn of_category(category: &str) -> Self {
        match category {
            "planet" => Self::Planet,
            "moon" => Self::Moon,
            _ => Self::Other,
        }
    }
}

/// Géométrie de la mise en page, en points egui.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutParams {
    /// De l'ancre au bord gauche du libellé, au milieu de sa hauteur.
    pub offset: Vec2,
    /// Marge intérieure du libellé (déjà comprise dans les tailles rendues par `size_of`).
    pub merge_gap: f32,
    pub split_gap: f32,
    /// Fenêtre (points) : un libellé qui déborde est ramené dedans AVANT la fusion (egui le ferait de toute façon, après la
    /// mise en page, et pourrait le faire chevaucher son voisin).
    pub screen: Rect,
}

/// Un libellé affiché : un corps seul, ou un groupe (`members.len() > 1`, corps principal en premier).
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub primary: ObjectId,
    pub members: Vec<ObjectId>,
    pub text: String,
    pub rect: Rect,
    /// Identité stable du libellé d'une image à la suivante (`assign_slots`) : celle de l'`Area` egui, indépendante du corps
    /// principal, qui peut changer.
    pub slot: u64,
}

/// Couples (ordre croissant) de corps groupés à l'image précédente.
pub type GroupedPairs = BTreeSet<(ObjectId, ObjectId)>;

fn pair(a: ObjectId, b: ObjectId) -> (ObjectId, ObjectId) {
    if a < b { (a, b) } else { (b, a) }
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn union(parent: &mut [usize], a: usize, b: usize) -> bool {
    let (ra, rb) = (root(parent, a), root(parent, b));
    if ra == rb {
        return false;
    }
    parent[ra.max(rb)] = ra.min(rb);
    true
}

/// Corps principal : la planète du système (non-lune), sinon le plus massif ; égalité : plus petit identifiant.
fn primary_first(members: &mut [&LabelItem]) {
    members.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then(b.gm_m3_per_s2.total_cmp(&a.gm_m3_per_s2))
            .then(a.id.cmp(&b.id))
    });
}

struct Layout<'a> {
    items: &'a [LabelItem],
    params: &'a LayoutParams,
    size_of: &'a dyn Fn(&str) -> Vec2,
    group_text: &'a dyn Fn(&str, usize) -> String,
}

impl Layout<'_> {
    fn rect(&self, anchor: Pos2, text: &str) -> Rect {
        let size = (self.size_of)(text);
        let min = anchor + self.params.offset - Vec2::new(0.0, size.y / 2.0);
        let screen = self.params.screen;
        // Qui ne tient pas à droite du marqueur passe à sa gauche (même écart), au lieu d'être ramené sur lui.
        let min_x = if min.x + size.x > screen.max.x {
            anchor.x - self.params.offset.x - size.x
        } else {
            min.x
        };
        // Ramené dans la fenêtre ; plus grand qu'elle, il reste collé au bord haut gauche.
        let x = min_x.min(screen.max.x - size.x).max(screen.min.x);
        let y = min.y.min(screen.max.y - size.y).max(screen.min.y);
        Rect::from_min_size(Pos2::new(x, y), size)
    }

    /// Les libellés affichés pour la partition `parent` (indices dans `items`).
    fn placed(&self, parent: &mut [usize]) -> Vec<Placed> {
        let mut by_root: Vec<(usize, Vec<&LabelItem>)> = Vec::new();
        for (i, item) in self.items.iter().enumerate() {
            let r = root(parent, i);
            match by_root.iter_mut().find(|(k, _)| *k == r) {
                Some((_, members)) => members.push(item),
                None => by_root.push((r, vec![item])),
            }
        }
        by_root
            .into_iter()
            .map(|(_, mut members)| {
                primary_first(&mut members);
                let primary = members[0];
                let text = if members.len() == 1 {
                    primary.name.clone()
                } else {
                    (self.group_text)(&primary.name, members.len() - 1)
                };
                Placed {
                    primary: primary.id,
                    members: members.iter().map(|m| m.id).collect(),
                    rect: self.rect(primary.anchor, &text),
                    text,
                    slot: 0,
                }
            })
            .collect()
    }
}

/// Mise en page des libellés de `items` (triés par identifiant par l'appelant ou non : le résultat n'en dépend pas).
/// Rend les libellés affichés et les couples groupés, à repasser en `previous` à l'image suivante.
///
/// `size_of` : taille d'un libellé, marge comprise. `group_text` : texte d'un groupe (nom du principal, nombre de masqués).
pub fn layout(
    items: &[LabelItem],
    previous: &GroupedPairs,
    params: &LayoutParams,
    size_of: &dyn Fn(&str) -> Vec2,
    group_text: &dyn Fn(&str, usize) -> String,
) -> (Vec<Placed>, GroupedPairs) {
    let mut sorted = items.to_vec();
    sorted.sort_by_key(|i| i.id);
    let ctx = Layout {
        items: &sorted,
        params,
        size_of,
        group_text,
    };
    let rects: Vec<Rect> = sorted.iter().map(|i| ctx.rect(i.anchor, &i.name)).collect();
    let mut parent: Vec<usize> = (0..sorted.len()).collect();
    // Passe 1 : libellés individuels qui se touchent (avec hystérésis pour les couples déjà groupés).
    for i in 0..sorted.len() {
        for j in (i + 1)..sorted.len() {
            let gap = if previous.contains(&pair(sorted[i].id, sorted[j].id)) {
                params.split_gap
            } else {
                params.merge_gap
            };
            if rects[i]
                .expand(gap / 2.0)
                .intersects(rects[j].expand(gap / 2.0))
            {
                union(&mut parent, i, j);
            }
        }
    }
    // Passe 2 : le libellé d'un groupe a une autre taille que ses membres ; deux libellés AFFICHÉS qui se touchent
    // fusionnent, jusqu'à ce qu'il n'en reste aucun couple (les groupes ne font que grandir : la boucle termine).
    let placed = loop {
        let placed = ctx.placed(&mut parent);
        let mut merged = false;
        for a in 0..placed.len() {
            for b in (a + 1)..placed.len() {
                let gap = params.merge_gap / 2.0;
                if placed[a]
                    .rect
                    .expand(gap)
                    .intersects(placed[b].rect.expand(gap))
                {
                    let index_of =
                        |id: ObjectId| sorted.iter().position(|i| i.id == id).unwrap_or(0);
                    merged |= union(
                        &mut parent,
                        index_of(placed[a].primary),
                        index_of(placed[b].primary),
                    );
                }
            }
        }
        if !merged {
            break placed;
        }
    };
    let mut pairs = GroupedPairs::new();
    for group in placed.iter().filter(|p| p.members.len() > 1) {
        for (n, a) in group.members.iter().enumerate() {
            for b in &group.members[n + 1..] {
                pairs.insert(pair(*a, *b));
            }
        }
    }
    let mut placed = placed;
    placed.sort_by_key(|p| p.primary);
    (placed, pairs)
}

// ---- Dessin et clics -----------------------------------------------------------------------------------------------------------

/// Marge intérieure d'un libellé, points.
const PAD: f32 = 3.0;
/// Écart de l'ancre au libellé (demi-glyphe du marqueur sélectionné + marge), pixels physiques.
const OFFSET_PX: f32 = 15.0;
/// Écart (points) sous lequel deux libellés fusionnent, et au-dessus duquel un couple fusionné se sépare : 2 px de marge pour
/// fusionner, 10 px pour se séparer (un libellé à 12 pt fait environ 16 px de haut : l'hystérésis couvre la moitié d'une ligne).
const MERGE_GAP: f32 = 2.0;
const SPLIT_GAP: f32 = 10.0;
const FONT_SIZE: f32 = 12.0;

/// Liste ouverte d'un groupe : ses membres sont FIGÉS à l'ouverture (seuls les objets supprimés en sortent), ce qui garde la
/// liste lisible et stable à 1 an/s, quand le regroupement change d'une image à l'autre.
#[derive(Debug, Clone, PartialEq)]
struct OpenList {
    /// Libellé qui l'a ouverte (`Placed::slot`).
    slot: u64,
    members: Vec<ObjectId>,
    /// Coin bas gauche du libellé d'où elle sort, suivi image par image tant qu'un libellé contient un de ses membres.
    below: Pos2,
    opener: Rect,
}

/// État des libellés entre deux images : couples groupés (hystérésis), identités des libellés, liste ouverte.
#[derive(Debug, Clone, Default)]
pub struct LabelState {
    pairs: GroupedPairs,
    slots: BTreeMap<ObjectId, u64>,
    next_slot: u64,
    open: Option<OpenList>,
    /// Couches egui des libellés peints à la dernière image (`pointer_over_label`).
    layers: Vec<egui::LayerId>,
}

impl LabelState {
    /// Membres de la liste ouverte, dans l'ordre figé à l'ouverture.
    pub fn open_members(&self) -> Option<&[ObjectId]> {
        self.open.as_ref().map(|o| o.members.as_slice())
    }

    /// Le pointeur en `pos` est-il sur un libellé, sans panneau ni fenêtre au-dessus ? Les libellés sont derrière tout le
    /// reste (`Order::Background`) : la couche du dessus en `pos` est alors une des leurs.
    pub fn pointer_over_label(&self, ctx: &egui::Context, pos: Pos2) -> bool {
        ctx.layer_id_at(pos)
            .is_some_and(|layer| self.layers.contains(&layer))
    }
}

/// Identités des libellés : un libellé garde celle qu'avait, à l'image précédente, son corps principal, sinon la plus petite
/// parmi ses membres, tant qu'aucun autre libellé de cette image ne la porte ; sinon une neuve. Ainsi un appui sur un libellé
/// et son relâchement à l'image suivante tombent sur le même widget egui même si le groupe a changé de corps principal.
fn assign_slots(placed: &mut [Placed], previous: &BTreeMap<ObjectId, u64>, next: &mut u64) {
    let mut used = BTreeSet::new();
    for label in placed.iter_mut() {
        let own = previous.get(&label.primary).copied();
        let any = label
            .members
            .iter()
            .filter_map(|m| previous.get(m))
            .min()
            .copied();
        let inherited = [own, any].into_iter().flatten().find(|s| !used.contains(s));
        label.slot = inherited.unwrap_or_else(|| {
            *next += 1;
            *next - 1
        });
        used.insert(label.slot);
    }
}

fn gm_of(view: &UiView<'_>, id: ObjectId) -> f64 {
    view.objects
        .get(id)
        .and_then(|o| o.properties.get(&PropertyKey::new(keys::GM)))
        .map_or(0.0, |q| q.value_si)
}

/// Les libellés à placer : un par marqueur dessiné dont l'objet existe, hors masses-tests (D68) et hors de la fenêtre.
pub fn items_of(
    view: &UiView<'_>,
    catalog: &Catalog,
    pixels_per_point: f32,
    screen: Rect,
) -> Vec<LabelItem> {
    view.marker_anchors
        .iter()
        .filter_map(|a| {
            let object = view.objects.get(a.id)?;
            let test_mass = view
                .categories
                .get(&object.category)
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass);
            let anchor = Pos2::new(a.px[0], a.px[1]) / pixels_per_point;
            (!test_mass && screen.contains(anchor)).then(|| LabelItem {
                id: a.id,
                anchor,
                name: display_name(object, catalog),
                rank: BodyRank::of_category(&object.category.0),
                gm_m3_per_s2: gm_of(view, a.id),
            })
        })
        .collect()
}

fn font() -> egui::FontId {
    egui::FontId::proportional(FONT_SIZE)
}

fn name_of(view: &UiView<'_>, catalog: &Catalog, id: ObjectId) -> String {
    view.objects
        .get(id)
        .map_or_else(|| format!("#{}", id.0), |o| display_name(o, catalog))
}

/// Les libellés de cette image : mise en page de `view.marker_anchors` en points egui (`ctx` mesure les textes), avec
/// l'hystérésis de `state`. `show` les peint ; les tests de `app` les confrontent aux marqueurs du monde réel.
pub fn place(
    ctx: &egui::Context,
    state: &mut LabelState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<Placed> {
    let ppp = ctx.pixels_per_point();
    let items = items_of(view, catalog, ppp, ctx.content_rect());
    if items.is_empty() {
        state.pairs.clear();
        state.slots.clear();
        return Vec::new();
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("ui-marker-labels-measure"),
    ));
    let size_of = |text: &str| {
        painter
            .layout_no_wrap(text.to_owned(), font(), egui::Color32::WHITE)
            .size()
            + Vec2::splat(2.0 * PAD)
    };
    let group_text = |name: &str, hidden: usize| {
        catalog.tr(
            ui::MARKER_GROUP,
            &[
                ("name", pandora_i18n::Arg::Str(name)),
                ("count", pandora_i18n::Arg::Int(hidden as i64)),
            ],
        )
    };
    let params = LayoutParams {
        offset: Vec2::new(OFFSET_PX / ppp, 0.0),
        merge_gap: MERGE_GAP,
        split_gap: SPLIT_GAP,
        screen: ctx.content_rect(),
    };
    let (mut placed, pairs) = layout(&items, &state.pairs, &params, &size_of, &group_text);
    state.pairs = pairs;
    assign_slots(&mut placed, &state.slots, &mut state.next_slot);
    state.slots = placed
        .iter()
        .flat_map(|p| p.members.iter().map(|m| (*m, p.slot)))
        .collect();
    placed
}

/// Peint les libellés et rend les commandes de sélection. Appelé à chaque image par `Ui::frame`.
pub fn show(
    ctx: &egui::Context,
    state: &mut LabelState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    let placed = place(ctx, state, view, catalog);
    refresh_open_list(state, view, &placed);
    state.layers.clear();
    let mut commands = Vec::new();
    for label in &placed {
        let selected =
            matches!(view.selected, Some(Selection::Object(id)) if label.members.contains(&id));
        let (command, layer) = draw(ctx, state, catalog, label, selected);
        state.layers.push(layer);
        commands.extend(command);
    }
    if state.open.is_some() {
        commands.extend(group_list(ctx, state, view, catalog));
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = None;
    }
    commands
}

/// La liste ouverte garde ses membres encore présents ; elle suit le libellé qui en contient un, se ferme sans membre ni libellé.
fn refresh_open_list(state: &mut LabelState, view: &UiView<'_>, placed: &[Placed]) {
    let Some(open) = state.open.as_mut() else {
        return;
    };
    open.members.retain(|id| view.objects.get(*id).is_some());
    let holder = placed.iter().find(|p| p.slot == open.slot).or_else(|| {
        placed
            .iter()
            .find(|p| p.members.iter().any(|m| open.members.contains(m)))
    });
    match holder {
        Some(label) if !open.members.is_empty() => {
            open.slot = label.slot;
            open.opener = label.rect;
            open.below = label.rect.left_bottom();
        }
        _ => state.open = None,
    }
}

fn draw(
    ctx: &egui::Context,
    state: &mut LabelState,
    catalog: &Catalog,
    label: &Placed,
    selected: bool,
) -> (Option<UiCommand>, egui::LayerId) {
    let grouped = label.members.len() > 1;
    let area = egui::Area::new(egui::Id::new(("ui-marker-label", label.slot)))
        .fixed_pos(label.rect.min)
        // Derrière tous les panneaux et fenêtres (Foreground, Middle) : un libellé ne les recouvre pas et ne leur prend pas
        // leurs clics. La liste ouverte, elle, est au-dessus (`group_list`).
        .order(egui::Order::Background)
        .movable(false);
    let shown = area.show(ctx, |ui| {
        egui::Frame::new()
            .fill(egui::Color32::from_black_alpha(150))
            .corner_radius(3.0)
            .inner_margin(PAD)
            .show(ui, |ui| {
                let text = egui::RichText::new(&label.text)
                    .font(font())
                    .color(if selected {
                        egui::Color32::from_rgb(255, 190, 110)
                    } else {
                        egui::Color32::from_rgb(235, 235, 240)
                    });
                let response = ui.add(
                    egui::Label::new(text)
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .sense(egui::Sense::click()),
                );
                if grouped {
                    response.on_hover_text(catalog.tr(
                        ui::MARKER_GROUP_HINT,
                        &[("count", pandora_i18n::Arg::Int(label.members.len() as i64))],
                    ))
                } else {
                    response
                }
            })
            .inner
    });
    let mut command = None;
    if shown.inner.clicked() {
        if grouped {
            let already = state.open.as_ref().is_some_and(|o| o.slot == label.slot);
            state.open = (!already).then(|| OpenList {
                slot: label.slot,
                members: label.members.clone(),
                below: label.rect.left_bottom(),
                opener: label.rect,
            });
        } else {
            command = Some(select(label.primary));
        }
    }
    (command, shown.response.layer_id)
}

fn select(id: ObjectId) -> UiCommand {
    UiCommand::Select(Some(Selection::Object(id)))
}

/// Liste des corps du groupe ouverte, sous son libellé et au-dessus de tout ; chaque bouton est identifié par l'`ObjectId` de
/// son corps (jamais par son rang : un corps qui sort de la liste ne change l'identité d'aucun autre). Un clic sélectionne et
/// ferme la liste, un clic ailleurs la ferme.
fn group_list(
    ctx: &egui::Context,
    state: &mut LabelState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Option<UiCommand> {
    let open = state.open.clone()?;
    let mut command = None;
    let list = egui::Area::new(egui::Id::new("ui-marker-group-list"))
        .fixed_pos(open.below + Vec2::new(0.0, 2.0))
        .order(egui::Order::Tooltip)
        .movable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                for id in &open.members {
                    let name = name_of(view, catalog, *id);
                    let clicked = ui.push_id(id.0, |ui| ui.button(name).clicked()).inner;
                    if clicked {
                        command = Some(select(*id));
                    }
                }
            });
        });
    let outside = ctx.input(|i| {
        i.pointer.any_click()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !list.response.rect.contains(p) && !open.opener.contains(p))
    });
    if command.is_some() || outside {
        state.open = None;
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMS: LayoutParams = LayoutParams {
        offset: Vec2::new(15.0, 0.0),
        merge_gap: 2.0,
        split_gap: 10.0,
        screen: Rect::from_min_max(Pos2::new(-1.0e6, -1.0e6), Pos2::new(1.0e6, 1.0e6)),
    };

    /// Largeur 7 pt par caractère, hauteur 18 pt, marge comprise.
    fn size_of(text: &str) -> Vec2 {
        Vec2::new(7.0 * text.chars().count() as f32 + 6.0, 18.0)
    }

    fn group_text(name: &str, hidden: usize) -> String {
        format!("{name} +{hidden}")
    }

    fn item(id: u64, name: &str, x: f32, y: f32, is_moon: bool, gm: f64) -> LabelItem {
        let rank = if is_moon {
            BodyRank::Moon
        } else {
            BodyRank::Planet
        };
        LabelItem {
            id: ObjectId(id),
            anchor: Pos2::new(x, y),
            name: name.to_owned(),
            rank,
            gm_m3_per_s2: gm,
        }
    }

    fn run(items: &[LabelItem], previous: &GroupedPairs) -> (Vec<Placed>, GroupedPairs) {
        layout(items, previous, &PARAMS, &size_of, &group_text)
    }

    fn no_overlap(placed: &[Placed]) -> bool {
        placed
            .iter()
            .enumerate()
            .all(|(a, p)| placed[a + 1..].iter().all(|q| !p.rect.intersects(q.rect)))
    }

    #[test]
    fn e12_3e_a_label_pushed_back_from_the_right_edge_does_not_cover_its_own_marker() {
        // Fenêtre de 1000 pt de large : le libellé d'une ancre à 20 pt du bord droit ne tient pas à sa droite.
        let screen = Rect::from_min_max(Pos2::ZERO, Pos2::new(1000.0, 600.0));
        let params = LayoutParams { screen, ..PARAMS };
        for x in [980.0, 995.0, 1000.0, 940.0, 500.0] {
            let items = [item(1, "Ganymede", x, 300.0, true, 1.0)];
            let (placed, _) = layout(&items, &GroupedPairs::new(), &params, &size_of, &group_text);
            let rect = placed[0].rect;
            let glyph = Rect::from_center_size(Pos2::new(x, 300.0), Vec2::splat(16.0));
            assert!(
                !rect.intersects(glyph),
                "x = {x} : {rect:?} couvre le marqueur"
            );
            assert!(
                screen.contains_rect(rect),
                "x = {x} : hors fenêtre {rect:?}"
            );
        }
        // Là où il tient, il reste à droite du marqueur.
        let (placed, _) = layout(
            &[item(1, "Io", 500.0, 300.0, true, 1.0)],
            &GroupedPairs::new(),
            &params,
            &size_of,
            &group_text,
        );
        assert_eq!(placed[0].rect.min.x, 515.0);
    }

    #[test]
    fn far_apart_markers_keep_their_own_label() {
        let items = [
            item(1, "Earth", 100.0, 100.0, false, 4.0e14),
            item(2, "Mars", 100.0, 300.0, false, 4.0e13),
        ];
        let (placed, pairs) = run(&items, &GroupedPairs::new());
        assert_eq!(placed.len(), 2);
        assert!(placed.iter().all(|p| p.members.len() == 1));
        assert_eq!(placed[0].text, "Earth");
        assert!(pairs.is_empty());
    }

    #[test]
    fn close_markers_become_one_label_named_after_the_planet_with_the_hidden_count() {
        // Les lunes sont plus proches de l'ancre de Jupiter que leurs libellés ne sont larges.
        let items = [
            item(5, "Io", 103.0, 100.0, true, 5.9e12),
            item(6, "Jupiter", 100.0, 100.0, false, 1.27e17),
            item(7, "Europa", 101.0, 104.0, true, 3.2e12),
            item(8, "Ganymede", 99.0, 97.0, true, 9.9e12),
        ];
        let (placed, _) = run(&items, &GroupedPairs::new());
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].text, "Jupiter +3");
        assert_eq!(placed[0].primary, ObjectId(6));
        // Le principal d'abord, puis les lunes de la plus massive à la moins massive.
        let order: Vec<u64> = placed[0].members.iter().map(|m| m.0).collect();
        assert_eq!(order, vec![6, 8, 5, 7]);
    }

    #[test]
    fn a_planet_leads_even_when_a_more_massive_star_is_in_the_group() {
        let mut sun = item(1, "Sun", 100.0, 100.0, false, 1.3e20);
        sun.rank = BodyRank::of_category("star");
        let mut pluto = item(3, "Pluto", 104.0, 100.0, false, 8.7e11);
        pluto.rank = BodyRank::of_category("dwarf_planet");
        let items = [
            sun,
            item(2, "Jupiter", 102.0, 100.0, false, 1.27e17),
            pluto,
            item(4, "Io", 103.0, 100.0, true, 5.9e12),
        ];
        let (placed, _) = run(&items, &GroupedPairs::new());
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].text, "Jupiter +3");
        // Sans planète : le corps qui n'est pas une lune avant les lunes, puis le plus massif.
        let (placed, _) = run(
            &[items[0].clone(), items[2].clone(), items[3].clone()],
            &GroupedPairs::new(),
        );
        assert_eq!(placed[0].text, "Sun +2");
    }

    #[test]
    fn without_a_planet_the_most_massive_body_leads() {
        let items = [
            item(1, "Ariel", 100.0, 100.0, true, 8.3e10),
            item(2, "Titania", 102.0, 100.0, true, 2.3e11),
            item(3, "Miranda", 104.0, 100.0, true, 4.4e9),
        ];
        let (placed, _) = run(&items, &GroupedPairs::new());
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].text, "Titania +2");
    }

    #[test]
    fn grouping_is_transitive_through_a_chain() {
        // A touche B, B touche C, A ne touche pas C : un seul groupe.
        let items = [
            item(1, "AAAAAAAA", 100.0, 100.0, false, 3.0),
            item(2, "BBBBBBBB", 100.0, 116.0, false, 2.0),
            item(3, "CCCCCCCC", 100.0, 132.0, false, 1.0),
        ];
        let (placed, _) = run(&items, &GroupedPairs::new());
        assert_eq!(placed.len(), 1, "{placed:?}");
        assert_eq!(placed[0].members.len(), 3);
    }

    #[test]
    fn two_group_labels_that_touch_are_merged_until_nothing_overlaps() {
        // Deux paires, chacune groupée ; leurs libellés de groupe (« Aa +1 » et « Bb +1 ») se touchent : fusion en un groupe.
        let items = [
            item(1, "Aa", 100.0, 100.0, false, 4.0),
            item(2, "x", 100.0, 100.0, true, 1.0),
            item(3, "Bb", 100.0, 119.0, false, 3.0),
            item(4, "y", 100.0, 119.0, true, 1.0),
        ];
        let (placed, _) = run(&items, &GroupedPairs::new());
        assert!(no_overlap(&placed), "{placed:?}");
    }

    /// Suite pseudo-aléatoire reproductible dans [0 ; 1[.
    fn lcg(state: &mut u64) -> f32 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*state >> 40) as f32 / (1_u64 << 24) as f32
    }

    #[test]
    fn no_pair_of_displayed_labels_overlaps_in_random_layouts() {
        let mut seed = 7_u64;
        for round in 0..300 {
            let n = 2 + round % 24;
            let spread = [30.0, 80.0, 200.0, 600.0][round % 4];
            let items: Vec<LabelItem> = (0..n)
                .map(|i| {
                    let name = format!("Corps{i}");
                    item(
                        i as u64,
                        &name,
                        300.0 + spread * lcg(&mut seed),
                        300.0 + spread * lcg(&mut seed),
                        i % 3 != 0,
                        f64::from(lcg(&mut seed)),
                    )
                })
                .collect();
            let (placed, pairs) = run(&items, &GroupedPairs::new());
            assert!(no_overlap(&placed), "tour {round} : {placed:?}");
            // Tout corps est dans exactement un libellé affiché.
            let mut all: Vec<u64> = placed
                .iter()
                .flat_map(|p| p.members.iter().map(|m| m.0))
                .collect();
            all.sort_unstable();
            assert_eq!(all, (0..n as u64).collect::<Vec<_>>(), "tour {round}");
            // Et la mise en page est stable : rejouée avec ses propres couples, elle ne change pas.
            let (again, _) = run(&items, &pairs);
            assert!(no_overlap(&again), "tour {round} (rejeu)");
        }
    }

    /// Deux corps de libellé « AAAA » séparés verticalement de `dy` points.
    fn two_at(dy: f32) -> Vec<LabelItem> {
        vec![
            item(1, "AAAA", 100.0, 100.0, false, 2.0),
            item(2, "BBBB", 100.0, 100.0 + dy, false, 1.0),
        ]
    }

    #[test]
    fn hysteresis_keeps_a_group_until_the_gap_exceeds_the_split_threshold() {
        // Hauteur d'un libellé : 18. Écart entre les rectangles = dy - 18.
        // Fusion si écart < 2 (dy < 20) ; séparation d'un couple déjà fusionné si écart >= 10 (dy >= 28).
        let grouped = |dy: f32, previous: &GroupedPairs| {
            let (placed, pairs) = run(&two_at(dy), previous);
            (placed.len() == 1, pairs)
        };
        let (is_group, pairs) = grouped(19.0, &GroupedPairs::new());
        assert!(is_group);
        // Écart de 6 : séparés s'ils ne l'étaient pas, groupés s'ils l'étaient.
        assert!(!grouped(24.0, &GroupedPairs::new()).0);
        assert!(grouped(24.0, &pairs).0);
        // Écart de 12 : séparés dans les deux cas.
        assert!(!grouped(30.0, &pairs).0);
    }

    #[test]
    fn a_gap_jittering_around_the_merge_threshold_flips_at_most_once() {
        // L'écart oscille de ±1,5 pt autour du seuil de fusion (dy = 20) : sans hystérésis, il y aurait une bascule à
        // chaque oscillation. Avec elle, une seule (fusion, puis maintien).
        let mut previous = GroupedPairs::new();
        let mut states = Vec::new();
        for frame in 0..40 {
            let dy = 20.0 + if frame % 2 == 0 { -1.5 } else { 1.5 };
            let (placed, pairs) = run(&two_at(dy), &previous);
            states.push(placed.len() == 1);
            previous = pairs;
        }
        let flips = states.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(flips <= 1, "{flips} bascules : {states:?}");
        assert!(states[39], "une fois fusionnés, ils le restent");
    }

    #[test]
    fn a_slow_sweep_flips_once_going_apart_and_once_coming_together() {
        let mut previous = GroupedPairs::new();
        let mut states = Vec::new();
        let sweep: Vec<f32> = (0..=60)
            .chain((0..=60).rev())
            .map(|k| 10.0 + k as f32)
            .collect();
        for dy in sweep {
            let (placed, pairs) = run(&two_at(dy), &previous);
            states.push(placed.len() == 1);
            previous = pairs;
        }
        let flips = states.windows(2).filter(|w| w[0] != w[1]).count();
        assert_eq!(flips, 2, "{states:?}");
    }
}
