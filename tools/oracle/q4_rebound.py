# SPDX-License-Identifier: GPL-3.0-or-later
# Ce fichier importe REBOUND (GPL-3.0) et n'est pas distribue avec le produit Pandora (D71, tools/oracle/README.md).
"""Oracle REBOUND du lot Q4, CA-24 (ecarts Pandora - REBOUND a + 1 et + 100 ans).
Usage : python -I tools/oracle/q4_rebound.py <q4r.txt> [cases]   (cases : newton,1pn,kepler ; defaut : les trois)
<q4r.txt> = lignes `Q4R ...` imprimees par le test `q4_rebound_pandora_side` (voir measurements/q4/pandora-side-raw.txt).
Unites : SI avec G = 1 et "masse" = GM (m^3/s^2) : GM exacts, aucune conversion.
A produit measurements/q4/rebound-results.txt (REBOUND 5.2.2). Hors produit, hors CI (D71).
"""
import sys, math, time, collections
import rebound

C = 299792458.0
data = collections.defaultdict(list)
for line in open(sys.argv[1], encoding="utf8"):
    if not line.startswith("Q4R "):
        continue
    _, case, label, idx, *vals = line.split()
    data[(case, label)].append(tuple(float(x) for x in vals))
cases = sys.argv[2].split(",") if len(sys.argv) > 2 else ["newton", "1pn", "kepler"]

def make_sim(init, pn):
    sim = rebound.Simulation()
    sim.G = 1.0
    sim.integrator = "ias15"
    sim.integrator.epsilon = 1e-9
    sim.dt = 86400.0
    for gm, x, y, z, vx, vy, vz in init:
        sim.add(m=gm, x=x, y=y, z=z, vx=vx, vy=vy, vz=vz)
    sim.t = 0.0
    if pn:
        mu0 = init[0][0]
        def force(reb):
            ps = reb.contents.particles
            n = reb.contents.N
            p0 = ps[0]
            rx = [0.0] * n; ry = [0.0] * n; rz = [0.0] * n
            sx = sy = sz = 0.0
            for i in range(1, n):
                p = ps[i]
                x = p.x - p0.x; y = p.y - p0.y; z = p.z - p0.z
                vx = p.vx - p0.vx; vy = p.vy - p0.vy; vz = p.vz - p0.vz
                r2 = x * x + y * y + z * z
                r = math.sqrt(r2)
                v2 = vx * vx + vy * vy + vz * vz
                rv = x * vx + y * vy + z * vz
                k = mu0 / (C * C * r2 * r)
                A = 4.0 * mu0 / r - v2
                ax = k * (A * x + 4.0 * rv * vx)
                ay = k * (A * y + 4.0 * rv * vy)
                az = k * (A * z + 4.0 * rv * vz)
                p.ax += ax; p.ay += ay; p.az += az
                m = p.m
                sx += m * ax; sy += m * ay; sz += m * az
            p0.ax -= sx / mu0; p0.ay -= sy / mu0; p0.az -= sz / mu0
        sim.additional_forces = force
        sim.force_is_velocity_dependent = 1
    return sim

JY = 31557600.0
print("REBOUND", rebound.__version__, rebound.__build__)
for case in cases:
    pn = case == "1pn"
    init = data[(case, "init")]
    sim = make_sim(init, pn)
    print(f"CASE {case} integrator={sim.integrator.name} epsilon={sim.integrator.epsilon} adaptive_mode={sim.integrator.adaptive_mode} G={sim.G} dt0={sim.dt} N={sim.N} 1PN={pn}")
    for label, years in (("1y", 1.0), ("100y", 100.0)):
        t0 = time.time()
        sim.integrate(years * JY, exact_finish_time=1)
        wall = time.time() - t0
        pand = data[(case, label)]
        worst = (0.0, -1)
        errs = []
        for i, p in enumerate(sim.particles):
            q = pand[i]
            d = math.dist((p.x, p.y, p.z), (q[1], q[2], q[3]))
            errs.append(d)
            if d > worst[0]:
                worst = (d, i)
        print(f"RESULT {case} {label} t_rebound={sim.t!r} wall_s={wall:.1f} max_dr_m={worst[0]:.6e} worst_body={worst[1]} per_body_m=" + ",".join(f"{e:.4e}" for e in errs))
