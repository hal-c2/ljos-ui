# Fits the blur under the colors scene's glass from the g-r profile along row 150:
# g-r(x) = k * (gauss_sigma * clarity-mix of the bars' g-r)(x) + o; reports sigma and the sharp share.
import sys, math
from PIL import Image
bars=["cc6666","cc9966","cccc66","66cc66","66cccc","6666cc","9966cc","cc66cc"]
B=[tuple(int(h[i:i+2],16) for i in (0,2,4)) for h in bars]
def gr(x): 
    i=min(7,max(0,int(x//50))); return B[i][1]-B[i][0]
def blurred(x,s):
    if s<0.3: return gr(x)
    n=int(4*s); w=[math.exp(-(d*d)/(2*s*s)) for d in range(-n,n+1)]
    return sum(wi*gr(x+0.5+d) for wi,d in zip(w,range(-n,n+1)))/sum(w)
def prof(p,y=150):
    im=Image.open(p).convert('RGB')
    if im.width!=400: im=im.resize((400,300),Image.BOX)
    xs=list(range(108,200))   # past the lens band at the left edge
    return xs,[im.getpixel((x,y))[1]-im.getpixel((x,y))[0] for x in xs]
def fit(xs,v):
    best=None
    for s in [x*0.5 for x in range(1,81)]:
        for c in [x/10 for x in range(0,11)]:
            m=[c*gr(x+0.5)+(1-c)*blurred(x,s) for x in xs]
            # least squares k, o
            n=len(m); mx=sum(m)/n; vy=sum(v)/n
            sxx=sum((a-mx)**2 for a in m); sxy=sum((a-mx)*(b-vy) for a,b in zip(m,v))
            k=sxy/sxx if sxx else 0; o=vy-k*mx
            e=math.sqrt(sum((k*a+o-b)**2 for a,b in zip(m,v))/n)
            if best is None or e<best[0]: best=(e,s,c,k,o)
    return best
for p in sys.argv[1:]:
    xs,v=prof(p); e,s,c,k,o=fit(xs,v)
    print('%-40s sigma %.1f sharp %.1f k %.2f o %+.1f rms %.2f'%(p.split('/r9/')[-1],s,c,k,o,e))
