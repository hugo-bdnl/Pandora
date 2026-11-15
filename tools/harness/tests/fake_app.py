"""Fausse application : imite les marqueurs stdout et les sorties de `pandora --metrics DIR` (mécanique du harnais seulement).

PANDORA_FAKE_MODE : ok | crash | nomarker | hang.
"""
import os
import shutil
import sys
import time
from pathlib import Path

FIX = Path(__file__).resolve().parent / "fixtures"
mode = os.environ.get("PANDORA_FAKE_MODE", "ok")
args = sys.argv[1:]
time.sleep(float(os.environ.get("PANDORA_FAKE_STARTUP", "0.05")))
if mode != "nomarker":
    print("PANDORA_FIRST_FRAME", flush=True)
if mode == "hang":
    time.sleep(60)
if mode == "crash":
    print("boom", file=sys.stderr)
    sys.exit(3)
if "--metrics" in args:
    d = Path(args[args.index("--metrics") + 1])
    d.mkdir(parents=True, exist_ok=True)
    shutil.copy(FIX / "frames_ok.csv", d / "frames.csv")
    shutil.copy(FIX / "run_ok.json", d / "run.json")
if mode != "nomarker":
    print("PANDORA_DONE", flush=True)
