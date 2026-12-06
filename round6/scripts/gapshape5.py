# Round 5: the open gap between the spacing-20 capsules, per row (logical y), Apple 2x vs Ljós.
# A column is open where the stripes show bare: pure black or white (lum <28 or >232).
import sys
from PIL import Image
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
run=sys.argv[1]
for look in ['light','dark']:
    print(f'== {run} {look}: open gap x-range at each y (center y 82); "closed" = no bare stripe between x 190 and 210')
    for app in ['apple','ljos']:
        im=Image.open(f'{run}/{app}/container-{look}.png').convert('RGB'); s=im.width//400
        out=[]
        for y in (82,81,80,78,76,72,68):
            yy=int((y+0.25)*s)
            open_=[x/s for x in range(190*s,210*s) if (lambda v: v<28 or v>232)(lum(im.getpixel((x,yy))))]
            out.append(f'y{y}: ' + (f'{min(open_):.1f}-{max(open_)+1/s:.1f}' if open_ else 'closed'))
        print(f'  {app:5}', ' | '.join(out))
