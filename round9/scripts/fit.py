# fit.py: coordinate descent over .clear's lens (edge, lensing, falloff, profile knots) against Apple's variants (light, Clear).
import os, sys, subprocess, math, shutil, json, re
from PIL import Image
T=os.environ['TMPDIR']; repo=os.path.expanduser('~/ljos-mac-check/ljos-ui-942'); here=repo+'/tools/liquid-glass-reference'
work=T+'/r12/fold/w'; shutil.rmtree(work,ignore_errors=True); shutil.copytree(here+'/scenes',work)
src=open(work+'/Glass.ljos').read()
src=src.replace('readonly property real tintAmount: tinted ? 1 : 0','readonly property real tintAmount: 0')
A=Image.open(T+'/r10/runs/clear/apple/variants-light.png').convert('RGB').resize((400,300),Image.BOX)
L=lambda c:0.299*c[0]+0.587*c[1]+0.114*c[2]
AL={(x,y):L(A.getpixel((x,y))) for x in range(225,375) for y in range(25,135)}
def render(E,K,F,knots):
    s=src
    s=re.sub(r'edge: variant \? side \* [0-9.]+',f'edge: variant ? side * {E}',s)
    s=re.sub(r'\(variant \? -?[0-9.]+ : -1.25\)',f'(variant ? {K} : -1.25)',s)
    s=re.sub(r'lensFalloff: variant \? [0-9.]+',f'lensFalloff: variant ? {F}',s)
    s=re.sub(r'readonly property list<real> clearProfile: \[[^\]]*\]','readonly property list<real> clearProfile: ['+', '.join('%.4f'%k for k in knots)+']',s)
    open(work+'/Glass.ljos','w').write(s)
    out=work+'/v.png'
    subprocess.run([repo+'/target/release/ljos','render',work,'--entry','VariantsScene.ljos','--size','400x300','--scale','2','--settle','1500','--system-fonts','--example','liquid-glass-reference','--out',out],capture_output=True,check=True)
    return Image.open(out).convert('RGB').resize((400,300),Image.BOX)
def score(J):
    def rms(xs,ys):
        v=[(AL[(x,y)]-L(J.getpixel((x,y))))**2 for x in xs for y in ys]; return math.sqrt(sum(v)/len(v))
    ys=range(55,106)
    return rms(range(230,262),ys), rms(range(338,370),ys), rms(range(262,338),range(30,55))
def total(p):
    l,r,t=score(render(*p[:3],p[3:])); return (l+r)/2+0.5*t,(l,r,t)
if __name__=='__main__':
    p=[float(x) for x in sys.argv[1:]]
    best,parts=total(p); print('start',p,round(best,2),[round(x,1) for x in parts],flush=True)
    steps=[0.02,0.08,0.4]+[0.15]*(len(p)-3)
    for rnd in range(int(os.environ.get('ROUNDS','3'))):
        for i in range(len(p)):
            for sgn in (1,-1):
                while True:
                    q=list(p); q[i]+=sgn*steps[i]
                    v,pp=total(q)
                    if v<best-0.05: p,best,parts=q,v,pp; print(rnd,i,[round(x,3) for x in p],round(best,2),[round(x,1) for x in parts],flush=True)
                    else: break
        steps=[s/2 for s in steps]
    print('best',[round(x,4) for x in p],round(best,2),[round(x,1) for x in parts])
