#!/bin/bash
# Mesure EF-31 en CLI (plan-p8 6.2). Sortie brute : measurements/p8/ef31-cli-runs.txt
cd D:/Projects/Pandora
B=target/release/pandora-sim.exe
OUT=measurements/p8/ef31-cli-runs.txt
SP=$1
CA=crates/sim-cli/tests/fixtures/ca23-p6-script.json
DEMO_SCRIPT=crates/world/tests/fixtures/demo-meteor-moon.json
DEMO=data/scenarios/demo-meteor-moon.pandora.json
: > $OUT
run() { # nom commande...
  name=$1; shift
  echo "### $name" >> $OUT
  echo "\$ $*" >> $OUT
  s=$(date +%s%N)
  "$@" > $SP/$name.json 2> $SP/$name.err; code=$?
  e=$(date +%s%N)
  echo "# exit=$code wall_ms=$(( (e - s) / 1000000 ))" >> $OUT
  cat $SP/$name.json >> $OUT; echo >> $OUT
  cat $SP/$name.err >> $OUT
}
# CA-23
run ca23_events_t6 $B events --script $CA --years 10 --testmasses full --threads 6
run ca23_events_t1 $B events --script $CA --years 10 --testmasses full --threads 1
run ca23_export $B scenario export --script $CA --testmasses full --out $SP/ca23.pandora.json
for t in 6 1 2 12; do
  run ca23_run_t$t $B scenario run --file $SP/ca23.pandora.json --years 10 --threads $t
done
# Démo : régénération puis comparaison au fichier versionné
run demo_export $B scenario export --script $DEMO_SCRIPT --testmasses full --neutral-build --out $SP/demo-regen.pandora.json
cmp $SP/demo-regen.pandora.json $DEMO && echo "# demo regeneration identical to versioned file (cmp)" >> $OUT
run demo_events_t6 $B events --script $DEMO_SCRIPT --years 0.1 --testmasses full --threads 6
run demo_events_file_script $B events --script $DEMO_SCRIPT --years 0.1 --testmasses full --threads 1
for t in 6 1 2 12; do
  run demo_run_t$t $B scenario run --file $DEMO --years 0.1 --threads $t
done
run demo_check $B scenario check --file $DEMO
cp $SP/ca23.pandora.json $SP/ca23-export.copy
