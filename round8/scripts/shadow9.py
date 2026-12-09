# Fits the small tier's shadow to Apple's heights scene: Ljós's model, the
# plate moved down by O, 1 - smoothstep over ±blur, alpha of black.
import sys, itertools
from PIL import Image
bars=["cc6666","cc9966","cccc66","66cc66","66cccc","6666cc","9966cc","cc66cc"]
B=[tuple(int(h[i:i+2],16) for i in (0,2,4)) for h in bars]
L=lambda c:0.299*c[0]+0.587*c[1]+0.114*c[2]
def samples(path):
    im=Image.open(path).convert('RGB'); s=im.width/400
    out=[]
    for k,cx in enumerate((25,75,125,175)):
        x=int(cx*s); b=L(B[k])
        col=[L(im.getpixel((x,y))) for y in range(im.height)]
        bot=max(y for y in range(im.height) if abs(col[y]-b)>15)
        for i in range(2,int(14*s)):
            out.append(((i+0.5)/s, col[bot+i]-b, b))
    return out
def model(d,b,O,blur,a):
    t=min(1,max(0,(d-O+blur)/(2*blur)))
    return -a*b*(1-t*t*(3-2*t))
def fit(S):
    best=None
    for O in [x/4 for x in range(16,48)]:
        for blur in [x/4 for x in range(2,32)]:
            for a in [x/1000 for x in range(4,120)]:
                e=sum((model(d,b,O,blur,a)-v)**2 for d,v,b in S)
                if best is None or e<best[0]: best=(e,O,blur,a)
    e,O,blur,a=best
    return O,blur,a,(e/len(S))**0.5
for p in sys.argv[1:]:
    S=samples(p); O,blur,a,rms=fit(S)
    base=(sum(v*v for _,v,_ in S)/len(S))**0.5
    print(p.split('/runs/')[-1], 'offset %.2f blur %.2f alpha %.3f rms %.2f (none %.2f)'%(O,blur,a,rms,base))
