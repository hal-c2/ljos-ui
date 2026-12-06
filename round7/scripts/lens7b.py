import os, math
from PIL import Image
T=os.environ['TMPDIR']
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def load(p, w):
    im=Image.open(p).convert('RGB')
    if im.width!=w: im=im.resize((w, im.height*w//im.width), Image.BOX)
    return im
def col(im,x,ys): return sum(lum(im.getpixel((x,y))) for y in ys)/len(ys)
def depth_profile(im,x0,x1,mid0,mid1,ys,bare_y,dirn):
    # fit glass = k*bare + off over the middle columns, then the deviation per column from the edge inward
    pts=[(col(im,x,[bare_y]),col(im,x,ys)) for x in range(mid0,mid1)]
    n=len(pts); mx=sum(p[0] for p in pts)/n; my=sum(p[1] for p in pts)/n
    k=sum((p[0]-mx)*(p[1]-my) for p in pts)/max(1e-9,sum((p[0]-mx)**2 for p in pts)); off=my-k*mx
    xs=range(x0,x1) if dirn>0 else range(x1-1,x0-1,-1)
    dev=[abs(col(im,x,ys)-(k*col(im,x,[bare_y])+off)) for x in xs]
    und=next((d for d in range(len(dev)) if all(v<12 for v in dev[d:])),None)
    return dev,und
R=f'{T}/r8/runs/clear'
for look in ['light']:
    A=load(f'{R}/apple/variants-{look}.png',400); L7=load(f'{R}/ljos/variants-{look}.png',400); L6=load(f'{T}/r7/runs/clear/ljos/variants-{look}.png',400)
    ys=range(60,101)
    for nm,im in (('apple',A),('ljos r6',L6),('ljos r7',L7)):
        dev,und=depth_profile(im,230,290,285,315,ys,15,1)
        print(f'.clear left, {nm:8} undisturbed from {und} pt | deviation per pt from the edge:',' '.join('%3d'%v for v in dev[:28]))
# sizes scene bands (640 wide)
for look in ['light','dark']:
    A=load(f'{R}/apple/sizes-{look}.png',640); C=load(f'{R}/ljos/sizes-{look}.png',640); X=load(f'{T}/r8/lens/sizes-{look}.png',640)
    def rms(a,b,xs,ys): v=[(lum(a.getpixel((x,y)))-lum(b.getpixel((x,y))))**2 for x in xs for y in ys]; return math.sqrt(sum(v)/len(v))
    for nm,x0,x1,ys in (('small 64x24 left',40,56,range(144,157)),('small right',88,104,range(144,157)),('medium 168x44 left',184,206,range(140,161)),('medium right',330,352,range(140,161)),('large 160x180 left',432,464,range(110,191)),('large right',560,592,range(110,191))):
        print(f'{look:5} sizes {nm:20}: current lens {rms(A,C,range(x0,x1),ys):5.1f} | Clear\'s lens {rms(A,X,range(x0,x1),ys):5.1f}')
