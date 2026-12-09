#!/usr/bin/env bash
# foldsweep.sh E LENS FALLOFF: renders the variants scene (light, Clear) with .clear's lens set so, prints band RMS.
set -euo pipefail
repo=~/ljos-mac-check/ljos-ui-942; here=$repo/tools/liquid-glass-reference
E=$1; K=$2; F=$3; out=$TMPDIR/r9/sweep/$E-$K-$F; rm -rf "$out"; mkdir -p "$out"
cp -R "$here/scenes" "$out/scenes"
sed -i '' "s/variant ? side \* 0.348/variant ? side * $E/; s/(variant ? -1.357 : -1.25)/(variant ? $K : -1.25)/; s/lensFalloff: variant ? 5.4/lensFalloff: variant ? $F/" "$out/scenes/Glass.ljos"
sed -i '' "s/readonly property real tintAmount: tinted ? 1 : 0/readonly property real tintAmount: 0/" "$out/scenes/Glass.ljos"
$repo/target/release/ljos render "$out/scenes" --entry VariantsScene.ljos --size 400x300 --settle 1500 --system-fonts --example liquid-glass-reference --out "$out/v.png" >/dev/null 2>&1
python3 - "$out/v.png" "$E $K $F" <<'PY'
import sys, math
from PIL import Image
L=lambda c:0.299*c[0]+0.587*c[1]+0.114*c[2]
import os
A=Image.open(os.environ['TMPDIR']+'/r9/runs/clear/apple/variants-light.png').convert('RGB').resize((400,300),Image.BOX)
J=Image.open(sys.argv[1]).convert('RGB')
def rms(xs,ys): v=[(L(A.getpixel((x,y)))-L(J.getpixel((x,y))))**2 for x in xs for y in ys]; return math.sqrt(sum(v)/len(v))
ys=range(55,106)
print(sys.argv[2], 'left %.1f right %.1f top %.1f'%(rms(range(230,262),ys),rms(range(338,370),ys),rms(range(262,338),range(30,55))))
PY
