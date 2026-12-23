// Exposition automatique (lot R2, OD-2 A, D38) : appareil photo physique, entièrement sur le GPU (aucune relecture).
//
// 1. `histogram` : histogramme des log2 de la luminance (cd/m², la valeur stockée divisée par la pré-exposition) d'un
//    pixel sur quatre. La classe 0 regroupe le noir (luminance < 2^-8 cd/m²).
// 2. `resolve` : luminance moyenne mesurée = moyenne géométrique des pixels plus clairs que `floor_lum`, en écartant les
//    émetteurs (au-delà de 2^18 cd/m² : le Soleil ; et les étoiles colorées, marquées en alpha). Une surface éclairée au-delà de ce seuil,
//    marquée elle aussi, reste dans la mesure. Si aucune surface éclairée notable n'est dans l'image (voir `MIN_COVERAGE`), l'appareil reste à sa sensibilité maximale (`floor_lum`) : les étoiles restent
//    visibles sans que la mesure monte avec elles. Le passage de l'un à l'autre est CONTINU : le poids `w` de la mesure
//    (0 : sensibilité maximale, 1 : mesure) croît avec la COUVERTURE PONDÉRÉE de l'image, où chaque pixel pèse
//    min(luminance / `LIT_LUM`, 1) : une grande surface faiblement éclairée (Miranda à 19,5 ua, 1 à 10 cd/m² sur tout l'écran)
//    pèse autant en aire qu'une petite surface plus claire, alors qu'une étoile (quelques pixels) ne pèse presque rien.
//    Facteur d'affichage = gris moyen / (luminance mesurée x pré-exposition),
//    BORNÉ PAR LES HAUTES LUMIÈRES : le centile `1 - highlight_tail` des pixels mesurés (99e par défaut) ne doit pas dépasser
//    la valeur d'affichage `highlight_display`. Sans cette borne, une grande surface sombre (les anneaux de Saturne devant
//    un disque 20 fois plus lumineux) tire la moyenne vers le bas et brûle la surface principale. Puis x 2^compensation,
//    adapté dans le temps en log2 (constante `tau_s`) ; `dt_s <= 0` : saut immédiat (première image, captures de
//    référence).

struct State {
    // Multiplicateur de la valeur stockée vers la valeur d'affichage linéaire.
    display_scale: f32,
    // Luminance moyenne mesurée (cd/m²) et EV100 correspondant (ISO 2720 : log2(L x 100 / 12,5)).
    avg_lum: f32,
    ev100: f32,
    pad: f32,
};

struct Params {
    size: vec2<u32>,
    bias_ev: f32,
    dt_s: f32,
    pre_exposure: f32,
    floor_lum: f32,
    ceil_lum: f32,
    middle_grey: f32,
    tau_s: f32,
    // Valeur d'affichage linéaire maximale du centile des hautes lumières ; part des pixels mesurés au-dessus de ce centile.
    highlight_display: f32,
    highlight_tail: f32,
    // Plafond maximal de la mesure, atteint seulement avec des surfaces éclairées bien au-delà de 2^18 cd/m².
    ceil_bright_lum: f32,
};

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> hist: array<atomic<u32>, 256>;
@group(0) @binding(2) var<uniform> p: Params;
@group(0) @binding(3) var<storage, read_write> state: State;

const BINS: u32 = 128u;
// Deux histogrammes de `BINS` classes : le courant, puis celui des surfaces marquées au-delà du seuil « émetteur ».
const ALL_BINS: u32 = 256u;
const LOG_MIN: f32 = -8.0;
const LOG_RANGE: f32 = 40.0;
const STEP: f32 = LOG_RANGE / 127.0;
// Luminance (cd/m²) au-delà de laquelle un pixel non marqué est un émetteur, écarté de la mesure.
const EMITTER_LUM: f32 = 262144.0;
// Alpha du tampon HDR au-delà duquel le pixel contient une étoile colorée, et en deçà duquel il est une surface marquée.
const EMITTER_ALPHA: f32 = 1.001;
const BRIGHT_ALPHA: f32 = -0.5;
const CEIL_SLOPE: f32 = 3.0;
// Classe de l'histogramme réservée aux émetteurs.
const EMITTER_BIN: u32 = 127u;
// Une surface éclairée est une zone d'au moins `MIN_COVERAGE` de l'image dont la luminance dépasse `LIT_LUM` (cd/m²) : une
// étoile (Sirius sur un pixel : ~2 cd/m²) n'en est pas une, un corps éclairé par le Soleil jusqu'à Pluton (~13 cd/m²) en est un.
const MIN_COVERAGE: f32 = 0.0005;
const LIT_LUM: f32 = 10.0;
// Réglages d'appareil (choix de réalisation, pas des mesures) : le poids de la mesure passe de 0 à 1 (lissé, en log2 du
// nombre d'échantillons pondérés) quand la couverture pondérée va de `ramp_start` à `ramp_end = MIN_COVERAGE x total`.
// `ramp_start = max(ramp_end / COVERAGE_RAMP, MIN_SAMPLES)`, plafonné à `ramp_end / MIN_RAMP_RATIO` (la rampe garde au moins
// une octave : dans une très petite fenêtre le plancher absolu cède, pour ne pas réintroduire de saut). À `ramp_end` et
// au-delà (et dès que la règle d'origine, `lit >= MIN_COVERAGE`, est vraie) le poids vaut exactement 1 : l'exposition des
// surfaces déjà mesurées est inchangée.
// `MIN_SAMPLES` est un nombre ABSOLU d'échantillons (pas une fraction de l'image) : le Soleil ponctuel (gaussienne de 0,75 px de
// `stars.wgsl`) a des ailes entre 10 et 2^18 cd/m² qui forment un anneau de taille fixe en pixels, mesuré à 12 à 14 échantillons
// pondérés au plus (fenêtres de 640x480 à 3840x2160, distances de 1,99 à 0,3 px de diamètre, décalages sous-pixel, mode
// agrandi). Une fraction de l'image seule le ferait franchir le bas de la rampe dans une petite fenêtre (ciel étoilé assombri).
// 48 laisse un facteur 3,4 sur ce maximum (le Soleil plus quelques planètes ponctuelles d'un pixel y tiennent encore).
// Hors Soleil, le ciel du vrai catalogue pèse au plus 1e-6 de l'image pondérée (< 2 échantillons à 1080p).
const COVERAGE_RAMP: f32 = 16.0;
const MIN_SAMPLES: f32 = 48.0;
const MIN_RAMP_RATIO: f32 = 2.0;

var<workgroup> local_hist: array<atomic<u32>, 256>;

@compute @workgroup_size(16, 16)
fn histogram(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li < ALL_BINS) {
        atomicStore(&local_hist[li], 0u);
    }
    workgroupBarrier();
    let xy = gid.xy * 2u;
    if (xy.x < p.size.x && xy.y < p.size.y) {
        let texel = textureLoad(hdr, vec2<i32>(xy), 0);
        let c = texel.rgb;
        let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) / p.pre_exposure;
        var bin = 0u;
        if (lum > 0.0) {
            let l = log2(lum);
            if (l >= LOG_MIN) {
                bin = 1u + u32(clamp((l - LOG_MIN) / STEP, 0.0, 126.0));
            }
        }
        // Étoile colorée (alpha > 1 : son disque, son point, ou un mélange qui en contient) : écartée quelle que soit sa
        // luminance. Surface marquée (alpha < 0) : comptée à part. Tout le reste suit la règle de luminance d'E1.2.
        if (texel.a > EMITTER_ALPHA) {
            bin = EMITTER_BIN;
        } else if (texel.a < BRIGHT_ALPHA) {
            bin += BINS;
        }
        atomicAdd(&local_hist[bin], 1u);
    }
    workgroupBarrier();
    if (li < ALL_BINS) {
        atomicAdd(&hist[li], atomicLoad(&local_hist[li]));
    }
}

@compute @workgroup_size(1)
fn resolve() {
    var counts: array<u32, 128>;
    var total = 0u;
    for (var i = 0u; i < BINS; i++) {
        counts[i] = atomicLoad(&hist[i]);
        total += counts[i];
        atomicStore(&hist[i], 0u);
    }
    // Émetteurs (Soleil : 2e9 cd/m²) : hors de la mesure, comme les étoiles colorées (classe réservée). Les surfaces
    // marquées sont ajoutées après : elles restent dans la mesure à toute luminance.
    let emitter_bin = u32(ceil((log2(EMITTER_LUM) - LOG_MIN) / STEP + 0.5));
    for (var i = emitter_bin; i < BINS; i++) {
        counts[i] = 0u;
    }
    var bright = 0u;
    var bright_log = 0.0;
    for (var i = 0u; i < BINS; i++) {
        let c = atomicLoad(&hist[BINS + i]);
        atomicStore(&hist[BINS + i], 0u);
        counts[i] += c;
        total += c;
        bright += c;
        bright_log += f32(c) * (LOG_MIN + (f32(i) - 0.5) * STEP);
    }
    // Plafond relevé sans saut : `ceil_lum` quand les surfaces marquées sont au seuil, puis `CEIL_SLOPE` diaphragmes par
    // diaphragme de leur luminance moyenne (géométrique) au-delà, jusqu'à `ceil_bright_lum`.
    var ceil_lum = p.ceil_lum;
    if (bright > 0u) {
        let above = max(bright_log / f32(bright) - log2(EMITTER_LUM), 0.0);
        ceil_lum = min(p.ceil_lum * exp2(CEIL_SLOPE * above), p.ceil_bright_lum);
    }
    let dark_bin = max(1u, u32(ceil((log2(p.floor_lum) - LOG_MIN) / STEP + 0.5)));
    let lit_bin = u32(ceil((log2(LIT_LUM) - LOG_MIN) / STEP + 0.5));
    var lit = 0.0;
    for (var i = lit_bin; i < BINS; i++) {
        lit += f32(counts[i]);
    }
    var n = 0.0;
    var s = 0.0;
    var weighted = 0.0;
    for (var i = dark_bin; i < BINS; i++) {
        let c = f32(counts[i]);
        let centre = LOG_MIN + (f32(i) - 0.5) * STEP;
        n += c;
        s += c * centre;
        weighted += c * min(exp2(centre) / LIT_LUM, 1.0);
    }
    // Poids de la mesure : 1 si la règle d'origine est vraie (exposition inchangée), sinon rampe continue sur la couverture
    // pondérée (un pixel au-dessus de `LIT_LUM` y pèse 1, donc elle vaut au moins le décompte d'origine).
    var w = 0.0;
    if (n > 0.0) {
        if (lit >= MIN_COVERAGE * f32(max(total, 1u))) {
            w = 1.0;
        } else {
            let ramp_end = MIN_COVERAGE * f32(max(total, 1u));
            let ramp_start = min(max(ramp_end / COVERAGE_RAMP, MIN_SAMPLES), ramp_end / MIN_RAMP_RATIO);
            let t = clamp(log2(max(weighted, 1e-6) / ramp_start) / log2(ramp_end / ramp_start), 0.0, 1.0);
            w = t * t * (3.0 - 2.0 * t);
        }
    }
    // Sensibilité maximale (aucune surface notable) ; la mesure, si elle pèse, s'y mélange en log2.
    var avg = clamp(p.floor_lum, p.floor_lum, ceil_lum);
    var target_log = log2(p.middle_grey / (avg * p.pre_exposure));
    if (w > 0.0) {
        let avg_metered = clamp(exp2(s / n), p.floor_lum, ceil_lum);
        var metered_log = log2(p.middle_grey / (avg_metered * p.pre_exposure));
        // Centile des hautes lumières : on descend de la classe la plus claire jusqu'à avoir compté `highlight_tail` des
        // pixels mesurés ; la borne supérieure de cette classe est la luminance retenue (côté prudent).
        let allowed = p.highlight_tail * n;
        var above = 0.0;
        var top = dark_bin;
        for (var i = BINS - 1u; i >= dark_bin; i--) {
            above += f32(counts[i]);
            if (above > allowed) {
                top = i;
                break;
            }
        }
        let highlight_lum = exp2(LOG_MIN + f32(top) * STEP);
        metered_log = min(metered_log, log2(p.highlight_display / (highlight_lum * p.pre_exposure)));
        if (w >= 1.0) {
            avg = avg_metered;
            target_log = metered_log;
        } else {
            avg = exp2(mix(log2(avg), log2(avg_metered), w));
            target_log = mix(target_log, metered_log, w);
        }
    }
    target_log += p.bias_ev;
    var current_log = target_log;
    if (p.dt_s > 0.0 && state.display_scale > 0.0) {
        let k = 1.0 - exp(-p.dt_s / p.tau_s);
        current_log = mix(log2(state.display_scale), target_log, k);
    }
    state.display_scale = exp2(current_log);
    state.avg_lum = avg;
    state.ev100 = log2(avg * 100.0 / 12.5);
}
