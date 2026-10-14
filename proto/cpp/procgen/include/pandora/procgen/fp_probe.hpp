// Sonde de compilation (spec 2.4, D1/D2, CA-05) : compilee DANS la bibliotheque pandora_procgen,
// elle prouve que le code de cette bibliotheque n'est ni fusionne (FMA) ni compile pour AVX.
// Appelee par les tests.
#pragma once

namespace pandora::procgen {

// Renvoie a*b+c pour des valeurs lues a l'execution telles que fl(a*b)+c != fma(a,b,c).
// Attendu : 0.0 (non fusionne). Une valeur -0x1p-60 revele une contraction FMA.
double fp_probe();

}  // namespace pandora::procgen
