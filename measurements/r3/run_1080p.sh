#!/bin/bash
# R3 en 1080p : un run = lancement du produit (zone client 1920 x 1080 en (0,0), PANDORA_MEASURE_SIZE) + gestes + arret.
# Usage : run_1080p.sh <manoeuvre|static|plane|u3> [present-mode]
set -u
MODE=$1; PM=${2:-}
OUT="D:\Projects\Pandora\measurements\r3\1080p"
D="powershell -NoProfile -ExecutionPolicy Bypass -File D:\Projects\Pandora\measurements\r3\drive1080.ps1"
export PANDORA_MACHINE="AMD Ryzen 5 5500, AMD Radeon RX 6700, 16 Go RAM, 1920x1080 (budget-performance.md s.1)"
mkdir -p "/d/Projects/Pandora/measurements/r3/1080p/$MODE"
$D -Action start -Metrics "D:/Projects/Pandora/measurements/r3/1080p/$MODE" ${PM:+-PresentMode $PM}
case $MODE in
 static)
  $D -Action do -Do "click:960:540;move:1260:340;wait:45000;shot:$OUT\static.png" ;;
 plane)
  $D -Action do -Do "click:960:540;move:1260:340;drag:1260:340:-828:60;move:1260:340;wait:45000;shot:$OUT\plane.png" ;;
 u3)
  $D -Action do -Do "click:960:540;click:1747:24;wait:500;click:1576:383;wait:1000;click:692:120;keys:^a;type:5.98e24;wait:500;shot:$OUT\u3-form.png;click:615:352;wait:1000;click:145:69;wait:600;shot:$OUT\u3-applied.png;move:1260:340;wait:500;shot:$OUT\u3-setup.png;wait:44000;shot:$OUT\u3-end.png" ;;
 manoeuvre)
  $D -Action do -Do "click:960:540;click:690:1034;move:1260:340;wheel:10:120;shot:$OUT\m1-near.png;wheel:-100:150;shot:$OUT\m2-far.png;wheel:100:150;drag:1260:340:500:60;drag:1260:340:-500:60;click:155:24;type:Saturne;keys:{ENTER};wait:7000;shot:$OUT\m3-saturne.png;wait:20000" ;;
esac
$D -Action stop
