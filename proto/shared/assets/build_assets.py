import csv, gzip, hashlib, json, sys, datetime
from pathlib import Path
from PIL import Image
import numpy as np
root = Path(r"C:\Users\Hugo\Documents\Projects\Pandora")
src = root/"assets"/"textures"
out = root/"proto"/"shared"/"assets"
(out/"textures").mkdir(parents=True, exist_ok=True)
(out/"catalog").mkdir(parents=True, exist_ok=True)
HYG_COMMIT="53e3df311869e813ace5f1ad2ec4ce909f13256c"
HYG_URL=f"https://codeberg.org/astronexus/hyg/src/commit/{HYG_COMMIT}/data/hyg/CURRENT/hyg_v44.csv.gz"
MAGLIM=9.5
today="2026-10-15"
sha=lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
entries=[]
for name in ["earth_day_4k","earth_night_4k","earth_normal_2k","earth_specular_2k","moon_4k","sun_2k"]:
    w=src/f"{name}.webp"; p=out/"textures"/f"{name}.png"
    im=Image.open(w); im.load()
    mode_in=im.mode
    a=np.asarray(im)
    im.save(p, format="PNG", optimize=True)
    b=np.asarray(Image.open(p))
    assert a.dtype==np.uint8 and a.shape==b.shape and b.dtype==np.uint8 and np.array_equal(a,b), name
    print(name, im.size, mode_in, "identical pixels:", a.size, "samples, max diff", int(np.abs(a.astype(int)-b.astype(int)).max()))
    entries.append({"file":f"textures/{name}.png","sha256":sha(p),"bytes":p.stat().st_size,
      "origin":f"assets/textures/{name}.webp (git, sha256 {sha(w)}); upstream Solar System Scope via owner's library, see assets/LICENSES.md",
      "date":today,"transformation":f"WebP decoded with Pillow {Image.__version__} (mode {mode_in}), re-encoded as 8-bit PNG (lossless, optimize=True); same resolution {im.size[0]}x{im.size[1]}; pixel-for-pixel equality verified"})
# catalogue
raw=Path(r"C:\tmp\hyg_dl\hyg.gz")
assert sha(raw)=="00b349893b9a53106dd488d8371e8d2fa586043e500bb3cdb8bff3931682197d"
rows=list(csv.DictReader(gzip.open(raw,"rt",encoding="utf-8")))
keep=[]; stats={"total":len(rows),"sol":0,"bad_dist":0,"too_faint":0}
for r in rows:
    if r["id"]=="0": stats["sol"]+=1; continue
    if float(r["dist"])>=100000: stats["bad_dist"]+=1; continue
    if float(r["mag"])>MAGLIM: stats["too_faint"]+=1; continue
    keep.append(r)
p=out/"catalog"/"hyg-subset.csv"
with open(p,"w",encoding="utf-8",newline="\n") as f:
    f.write("id,x_pc,y_pc,z_pc,mag,ci,proper\n")
    w=csv.writer(f,lineterminator="\n")
    for r in keep: w.writerow([r["id"],r["x"],r["y"],r["z"],r["mag"],r["ci"],r["proper"]])
print(stats,"kept",len(keep),"no ci",sum(1 for r in keep if not r["ci"]), "named",sum(1 for r in keep if r["proper"]))
entries.append({"file":"catalog/hyg-subset.csv","sha256":sha(p),"bytes":p.stat().st_size,
  "origin":f"HYG Database v4.4, {HYG_URL} (Codeberg astronexus/hyg commit {HYG_COMMIT}, file sha256 00b349893b9a53106dd488d8371e8d2fa586043e500bb3cdb8bff3931682197d = Git LFS oid)",
  "date":today,"transformation":f"columns id,x,y,z,mag,ci,proper kept (x,y,z renamed x_pc,y_pc,z_pc, values copied as text); rows removed: Sol (id 0), dist>=100000 pc (missing/dubious parallax), mag>{MAGLIM}; ci left empty when unknown; {len(keep)} rows"})
(out/"MANIFEST.json").write_text(json.dumps({"formatVersion":1,"generatedBy":"S2 (spec 002)","files":entries},indent=2)+"\n",encoding="utf-8")
