#!/bin/bash
# usage: cap.sh name scenario present [env...]
TRACY="$LOCALAPPDATA/Microsoft/WinGet/Packages/wolfpld.tracy_Microsoft.Winget.Source_8wekyb3d8bbwe"
n=$1; scn=$2; pm=$3; shift 3
mkdir -p tr
( "$TRACY/tracy-capture.exe" -o tr/$n.tracy -f -s 40 > tr/$n.log 2>&1 & )
sleep 3
env "$@" target-prof/release/pandora-lab.exe --scenario $scn --warmup-s 5 --duration-s 20 --present $pm --out tr/$n-run > /dev/null 2>&1
sleep 6
"$TRACY/tracy-csvexport.exe" -u tr/$n.tracy > tr/$n.csv
