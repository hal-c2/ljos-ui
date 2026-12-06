# Round 4: controls-scene geometry in logical points (Apple 2x, Ljós 1x).
import sys
from PIL import Image
R=sys.argv[1]
bars=["cc6666","cc9966","cccc66","66cccc","66cc66","66cccc","6666cc","9966cc","cc66cc"]
B=[tuple(int(h[i:i+2],16) for i in (0,2,4)) for h in ["cc6666","cc9966","cccc66","66cc66","66cccc","6666cc","9966cc","cc66cc"]]
def load(app,look):
    im=Image.open(f'{R}/{app}/controls-{look}.png').convert('RGB'); return im, im.width/480
def blue(c): return c[2]>200 and c[0]<80 and c[1]<170
def run_x(im,s,y,pred,x0=0,x1=480):
    yy=int(y*s); xs=[x for x in range(int(x0*s),int(x1*s)) if pred(im.getpixel((x,yy)))]
    return (min(xs)/s, (max(xs)+1)/s) if xs else None
def offbar(im,s,y,x0,x1,th=24):
    # where the row differs from the bar beneath (glass, plate, text)
    yy=int(y*s); xs=[]
    for x in range(int(x0*s),int(x1*s)):
        c=im.getpixel((x,yy)); b=B[min(7,int(x/s)//60)]
        if sum(abs(c[i]-b[i]) for i in range(3))>th: xs.append(x)
    return (min(xs)/s,(max(xs)+1)/s) if xs else None
for look in sys.argv[2:]:
    for app in ['apple','ljos']:
        im,s=load(app,look)
        sw=run_x(im,s,102,blue,0,300)
        seg_sel=run_x(im,s,202,blue,0,320)
        seg_bar=offbar(im,s,194,0,320)     # near the bar's top edge, above the text
        tb=offbar(im,s,264,0,320)
        # toolbar buttons: runs of off-bar pixels along the middle row, gaps >= 4 pt
        yy=int(272*s); on=[sum(abs(im.getpixel((x,yy))[i]-B[min(7,int(x/s)//60)][i]) for i in range(3))>24 for x in range(int(320*s))]
        runs=[];st=None
        for x,v in enumerate(on+[False]):
            if v and st is None: st=x
            if not v and st is not None:
                if runs and (st-runs[-1][1])/s<3: runs[-1]=(runs[-1][0],x)
                else: runs.append((st,x))
                st=None
        btn=[(round(a/s,1),round(b/s,1)) for a,b in runs if (b-a)/s>10]
        print(f'{look:5} {app:5} switch track x {sw[0]:.1f}-{sw[1]:.1f} (w {sw[1]-sw[0]:.1f}) | selected segment {seg_sel[0]:.1f}-{seg_sel[1]:.1f} (w {seg_sel[1]-seg_sel[0]:.1f}) | segment bar {seg_bar[0]:.1f}-{seg_bar[1]:.1f} (w {seg_bar[1]-seg_bar[0]:.1f}, /3 {(seg_bar[1]-seg_bar[0])/3:.1f}) | toolbar {tb[0]:.1f}-{tb[1]:.1f} (w {tb[1]-tb[0]:.1f}) buttons {btn}')
