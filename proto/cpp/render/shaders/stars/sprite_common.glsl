// Sprites gaussiens communs aux etoiles et a la galaxie (lot G4).
//
// Un sprite est un quad dont la luminance de pixel suit une gaussienne d'ecart-type SPRITE_SIGMA_PX
// centree sur la position projetee (non arrondie au pixel : pas de scintillement en mouvement). Le
// flux integre F (somme des luminances de pixel) est conserve : pic = F / (2 pi sigma^2). Le quad
// couvre la gaussienne jusqu'a ce que sa luminance tombe sous SPRITE_PEAK_CUTOFF, soit environ un
// niveau de quantification 8 bits apres ACES et sRGB (0.0015 -> 1 / 255) : une etoile brillante a donc
// naturellement une aureole plus large, sans aucun reglage de taille.
#ifndef SPRITE_COMMON_GLSL
#define SPRITE_COMMON_GLSL

const float SPRITE_PI = 3.14159265358979;
const float SPRITE_SIGMA_PX = 0.85;
const float SPRITE_PEAK_CUTOFF = 0.0015;
const float SPRITE_MAX_RADIUS_PX = 24.0;
const float SPRITE_PEAK_PER_FLUX = 1.0 / (2.0 * SPRITE_PI * SPRITE_SIGMA_PX * SPRITE_SIGMA_PX);

// Norme sans depassement de f32 pour des vecteurs jusqu'a ~1e27 m (le carre vaudrait 1e54).
float safeLength(vec3 v) {
    return length(v * 1.0e-12) * 1.0e12;
}

// Demi-cote (px) du quad pour un flux integre `flux` ; 0 si le pic est sous le seuil (invisible).
float spriteRadiusPx(float flux) {
    const float peak = flux * SPRITE_PEAK_PER_FLUX;
    if (!(peak > SPRITE_PEAK_CUTOFF)) {
        return 0.0;
    }
    return min(SPRITE_SIGMA_PX * sqrt(2.0 * log(peak / SPRITE_PEAK_CUTOFF)), SPRITE_MAX_RADIUS_PX);
}

// Sommet `corner` (-1 / +1 par axe) du quad d'un sprite dont le centre est a la direction `dView`
// (repere de vue, camera vers -Z, pas necessairement unitaire). `projDiag` = P00, P11 de la matrice de
// projection ; profondeur 0 (infini, reverse-Z). Renvoie false si le sprite est elimine (derriere la
// camera, hors ecran, invisible) : `pos` est alors hors du volume de clip.
bool placeSprite(vec3 dView, float radiusPx, vec2 projDiag, vec2 extent, vec2 corner, out vec4 pos,
                 out vec2 offsetPx) {
    pos = vec4(2.0, 2.0, 2.0, 1.0);
    offsetPx = vec2(0.0);
    if (!(radiusPx > 0.0) || !(dView.z < 0.0)) {
        return false;
    }
    const vec2 ndc = projDiag * dView.xy / -dView.z;
    const vec2 margin = vec2(1.0) + radiusPx * 2.0 / extent;
    if (!all(lessThanEqual(abs(ndc), margin))) {  // fausse aussi pour NaN
        return false;
    }
    offsetPx = corner * radiusPx;
    pos = vec4(ndc + offsetPx * 2.0 / extent, 0.0, 1.0);
    return true;
}

#endif
