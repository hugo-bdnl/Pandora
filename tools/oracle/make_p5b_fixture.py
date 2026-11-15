# SPDX-License-Identifier: GPL-3.0-or-later
# Ce fichier importe REBOUND (GPL-3.0) et n'est pas distribue avec le produit Pandora (D71, tools/oracle/README.md).
"""Fixture REBOUND du test T9 (lot P5b, evenements-corps-massifs.md section 10).

Usage : python -I tools/oracle/make_p5b_fixture.py <entree> <sortie>

<entree> : etats de depart juste apres l'evenement, ecrits UNE fois par le test ignore `t9_dump_inputs`
(`CASE nom n t_e` puis n lignes `id GM x y z vx vy vz`, SI). <sortie> : la fixture `p5b_events.txt`.
Les SORTIES (positions et vitesses a + 1 an et + 100 ans) sont celles de REBOUND ; le simulateur n'en produit aucune.
Les parametres de l'oracle sont LUS dans l'installation (sim.integrator.epsilon, adaptive_mode), jamais supposes.
"""
import datetime
import sys

import rebound

YEAR_S = 365.25 * 86400.0
HORIZONS_S = [1.0 * YEAR_S, 100.0 * YEAR_S]
SIM_DT_S = 864.0  # pas initial indicatif ; IAS15 est adaptatif


def read_cases(path):
    cases, lines = [], open(path, encoding="utf-8").read().splitlines()
    i = 0
    while i < len(lines):
        _, name, n, t_e = lines[i].split()
        rows = [lines[i + 1 + k].split() for k in range(int(n))]
        cases.append((name, float(t_e), rows))
        i += 1 + int(n)
    return cases


def main(src, dst):
    probe = rebound.Simulation()
    probe.integrator = "ias15"
    out = [
        "# Fixture REBOUND du test T9 (lot P5b) : evenement massif puis oracle independant",
        f"# rebound_version: {rebound.__version__}",
        "# integrator: ias15",
        f"# epsilon: {probe.integrator.epsilon!r}",
        f"# adaptive_mode: {probe.integrator.adaptive_mode}",
        f"# min_dt: {probe.integrator.min_dt!r}",
        "# G: 1 (masses = GM en m^3/s^2), unites m et s, repere ICRF barycentrique comme Pandora",
        "# exact_finish_time: 1",
        f"# sim_dt_initial_s: {SIM_DT_S!r}",
        "# forces: newtoniennes seules (1PN coupe : l'oracle est newtonien)",
        "# horizons_s: " + " ".join(repr(h) for h in HORIZONS_S),
        "# initial_states: etat massif de Pandora juste apres l'evenement (coupe exacte a t_e), figes depuis le test ignore",
        "#   t9_dump_inputs ; colonnes : id GM x y z vx vy vz",
        f"# generated: {datetime.date.today().isoformat()}",
        "# generator: tools/oracle/make_p5b_fixture.py ; ne jamais regenerer les sorties avec le simulateur",
    ]
    for name, t_e, rows in read_cases(src):
        sim = rebound.Simulation()
        sim.G = 1.0
        sim.integrator = "ias15"
        sim.dt = SIM_DT_S
        sim.t = 0.0
        out.append(f"CASE {name} {len(rows)} {t_e!r}")
        out.append("INIT")
        for r in rows:
            out.append(" ".join(r))
            _, m, x, y, z, vx, vy, vz = r
            sim.add(m=float(m), x=float(x), y=float(y), z=float(z), vx=float(vx), vy=float(vy), vz=float(vz))
        sim.exact_finish_time = 1
        for h in HORIZONS_S:
            sim.integrate(h)
            out.append(f"AT {t_e + h!r}")
            for r, p in zip(rows, sim.particles):
                out.append(" ".join([r[0], r[1]] + [repr(v) for v in (p.x, p.y, p.z, p.vx, p.vy, p.vz)]))
        out.append("END")
    open(dst, "w", encoding="utf-8", newline="\n").write("\n".join(out) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
