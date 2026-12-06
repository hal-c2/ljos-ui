# Round 7: lens profiles. RMS luminance difference to Apple (box-downsampled to 1x) in a glass's edge bands,
# rows through its middle; and how deep from the edge the picture differs from the bare backdrop.
import os, sys, math
from PIL import Image
T=os.environ['TMPDIR']
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def load(p, w):
    im=Image.open(p).convert('RGB')
    if im.width!=w: im=im.resize((w, im.height*w//im.width), Image.BOX)
    return im
def rms(a,b,xs,ys): v=[(lum(a.getpixel((x,y)))-lum(b.getpixel((x,y))))**2 for x in xs for y in ys]; return math.sqrt(sum(v)/len(v))
def depth(im,x0,dirn,ys,bare_y,limit):
    # first depth d after which every column to `limit` is within 10 levels of the bare stripes
    cols=[]
    for d in range(limit):
        x=x0+dirn*d; m=sum(abs(lum(im.getpixel((x,y)))-lum(im.getpixel((x,bare_y)))) for y in ys)/len(ys); cols.append(m)
    for d in range(limit):
        if all(c<10 for c in cols[d:]): return d
    return None
R=f'{T}/r8/runs/clear'
for look in ['light','dark']:
    A=load(f'{R}/apple/variants-{look}.png',400); L7=load(f'{R}/ljos/variants-{look}.png',400); L6=load(f'{T}/r7/runs/clear/ljos/variants-{look}.png',400)
    ys=range(55,106)
    for nm,x0,x1 in (('clear left band x230-262',230,262),('clear right band x338-370',338,370)):
        print(f'{look:5} .clear {nm}: RMS vs Apple r6 {rms(A,L6,range(x0,x1),ys):5.1f} -> r7 {rms(A,L7,range(x0,x1),ys):5.1f}')
    print(f'{look:5} .clear undisturbed from (pt in from the left edge): Apple {depth(A,230,1,ys,15,40)} r6 {depth(L6,230,1,ys,15,40)} r7 {depth(L7,230,1,ys,15,40)}')
# regular glass: current lens vs Clear's lens profile
for look in ['light','dark']:
    for scene,bands in (('container',[('capsule 100x44 left end',95,117,range(192,213)),('capsule right end',173,195,range(192,213))]),
                        ('variants',[('regular 140x100 left band',30,62,range(55,106)),('regular right band',138,170,range(55,106))])):
        A=load(f'{R}/apple/{scene}-{look}.png',400); C=load(f'{R}/ljos/{scene}-{look}.png',400); X=load(f'{T}/r8/lens/{scene}-{look}.png',400)
        for nm,x0,x1,ys in bands:
            print(f'{look:5} {scene:9} {nm:28}: RMS vs Apple, current lens {rms(A,C,range(x0,x1),ys):5.1f} | Clear\'s lens {rms(A,X,range(x0,x1),ys):5.1f}')
