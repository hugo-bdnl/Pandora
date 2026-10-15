// det_math : seul point d'entree autorise pour pow, exp, log, sin, cos, atan2... dans sim/ et
// procgen/ (spec 002, 2.4, D3). Implementation portable ecrite pour ce depot (aucun code tiers,
// aucune licence a consigner) : uniquement + - * / floor frexp ldexp sqrt, donc identique bit a bit
// sur toute machine x86-64 (SSE2, sans FMA, /fp:precise). Precision documentee : au plus 8 ulp sur
// les domaines ci-dessous (mesuree contre des references decimales a 60 chiffres, tests de sim).
// Pas de gestion de errno ni de flags.
#pragma once

namespace pandora::det_math {

// exp(x) : |x| fini ; > 709.78 donne +inf, < -745.13 donne 0.
double exp(double x);

// log(x) : x > 0 fini (sinon NaN).
double log(double x);

// Precision de pow : erreur relative ~ (1 + |y ln x|) ulp (log x porte en double + terme correctif,
// pas en double-double) ; <= 8 ulp tant que |y ln x| <~ 4, ce qui couvre l'usage (7! eps)^(1/7).
// pow(x, y) : x > 0 fini et y fini (sinon NaN), sauf x == 0 avec y > 0 qui donne 0. Resultat hors
// plage : +inf ou 0.
double pow(double x, double y);

// sin(x), cos(x) : |x| < 1.6e6 (reduction a trois termes de pi/2) ; sinon NaN.
double sin(double x);
double cos(double x);

// atan2(y, x) : valeurs finies ; atan2(0, 0) = 0 ; le signe de y decide de la branche pour x < 0.
double atan2(double y, double x);

}  // namespace pandora::det_math
