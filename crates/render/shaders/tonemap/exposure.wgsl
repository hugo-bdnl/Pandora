// Exposition automatique (lot R2, OD-2 A, D38) : appareil photo physique, entièrement sur le GPU (aucune relecture).
//
// 1. `histogram` : histogramme des log2 de la luminance (cd/m², la valeur stockée divisée par la pré-exposition) d'un
//    pixel sur quatre. La classe 0 regroupe le noir (luminance < 2^-8 cd/m²).
// 2. `resolve` : luminance moyenne mesurée = moyenne géométrique des pixels plus clairs que `floor_lum`, en écartant les
//    émetteurs (au-delà de 2^18 cd/m² : le Soleil). Si aucune surface éclairée notable n'est dans l'image (voir `MIN_COVERAGE`), l'appareil reste à sa sensibilité maximale (`floor_lum`) : les étoiles restent
//    visibles sans que la mesure monte avec elles. Facteur d'affichage = gris moyen / (luminance mesurée x pré-exposition),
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
    pad2: f32,
};

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> hist: array<atomic<u32>, 128>;
@group(0) @binding(2) var<uniform> p: Params;
@group(0) @binding(3) var<storage, read_write> state: State;

const BINS: u32 = 128u;
const LOG_MIN: f32 = -8.0;
const LOG_RANGE: f32 = 40.0;
const STEP: f32 = LOG_RANGE / 127.0;
// Luminance (cd/m²) au-delà de laquelle un pixel est un émetteur, écarté de la mesure.
const EMITTER_LUM: f32 = 262144.0;
// Une surface éclairée est une zone d'au moins `MIN_COVERAGE` de l'image dont la luminance dépasse `LIT_LUM` (cd/m²) : une
// étoile (Sirius sur un pixel : ~2 cd/m²) n'en est pas une, un corps éclairé par le Soleil jusqu'à Pluton (~13 cd/m²) en est un.
const MIN_COVERAGE: f32 = 0.0005;
const LIT_LUM: f32 = 10.0;

var<workgroup> local_hist: array<atomic<u32>, 128>;

@compute @workgroup_size(16, 16)
fn histogram(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li < BINS) {
        atomicStore(&local_hist[li], 0u);
    }
    workgroupBarrier();
    let xy = gid.xy * 2u;
    if (xy.x < p.size.x && xy.y < p.size.y) {
        let c = textureLoad(hdr, vec2<i32>(xy), 0).rgb;
        let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) / p.pre_exposure;
        var bin = 0u;
        if (lum > 0.0) {
            let l = log2(lum);
            if (l >= LOG_MIN) {
                bin = 1u + u32(clamp((l - LOG_MIN) / STEP, 0.0, 126.0));
            }
        }
        atomicAdd(&local_hist[bin], 1u);
    }
    workgroupBarrier();
    if (li < BINS) {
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
    // Émetteurs (Soleil : 2e9 cd/m²) : hors de la mesure. Une surface diffuse éclairée par le Soleil reste sous 1e5 cd/m².
    let emitter_bin = u32(ceil((log2(EMITTER_LUM) - LOG_MIN) / STEP + 0.5));
    for (var i = emitter_bin; i < BINS; i++) {
        counts[i] = 0u;
    }
    let dark_bin = max(1u, u32(ceil((log2(p.floor_lum) - LOG_MIN) / STEP + 0.5)));
    let lit_bin = u32(ceil((log2(LIT_LUM) - LOG_MIN) / STEP + 0.5));
    var lit = 0.0;
    for (var i = lit_bin; i < BINS; i++) {
        lit += f32(counts[i]);
    }
    var n = 0.0;
    var s = 0.0;
    for (var i = dark_bin; i < BINS; i++) {
        let c = f32(counts[i]);
        n += c;
        s += c * (LOG_MIN + (f32(i) - 0.5) * STEP);
    }
    var avg = p.floor_lum;
    var metered = false;
    if (n > 0.0 && lit >= MIN_COVERAGE * f32(max(total, 1u))) {
        avg = exp2(s / n);
        metered = true;
    }
    avg = clamp(avg, p.floor_lum, p.ceil_lum);
    var target_log = log2(p.middle_grey / (avg * p.pre_exposure));
    if (metered) {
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
        target_log = min(target_log, log2(p.highlight_display / (highlight_lum * p.pre_exposure)));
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
