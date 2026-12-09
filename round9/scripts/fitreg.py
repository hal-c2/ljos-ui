# fit.py: coordinate descent over .clear's lens (edge, lensing, falloff, profile knots) against Apple's variants (light, Clear).
import os, sys, subprocess, math, shutil, json, re
from PIL import Image
T=os.environ['TMPDIR']; repo=os.path.expanduser('~/ljos-mac-check/ljos-ui-942'); here=repo+'/tools/liquid-glass-reference'
work=T+'/r12/fold/wr'; shutil.rmtree(work,ignore_errors=True); shutil.copytree(here+'/scenes',work)
src=open(work+'/Glass.ljos').read()
src=src.replace('readonly property real tintAmount: tinted ? 1 : 0','readonly property real tintAmount: 0')
A=Image.open(T+'/r10/runs/clear/apple/container-'+os.environ.get('LOOK','light')+'.png').convert('RGB').resize((400,300),Image.BOX)
L=lambda c:0.299*c[0]+0.587*c[1]+0.114*c[2]
AL={(x,y):L(A.getpixel((x,y))) for x in range(90,310) for y in range(55,230)}
def render(E,K,F,knots):
    s=src
    s=re.sub(r'Math.min\(12, side \* 0.23\)',f'Math.min(12, side * {E})',s)
    s=re.sub(r'\(variant \? -1.357 : -1.25\)',f'(variant ? -1.357 : {K})',s)
    s=re.sub(r'lensFalloff: variant \? 5.4 : 2',f'lensFalloff: variant ? 5.4 : {F}',s)
    s=re.sub(r'readonly property list<real> plainProfile: \[[^\]]*\]','readonly property list<real> plainProfile: ['+', '.join('%.4f'%k for k in knots)+']',s)
    if os.environ.get('LOOK')=='dark': s=s.replace('readonly property bool dark: false','readonly property bool dark: true')
    open(work+'/Glass.ljos','w').write(s)
    out=work+'/v.png'
    subprocess.run([repo+'/target/release/ljos','render',work,'--entry','ContainerScene.ljos','--size','400x300','--scale','2','--settle','1500','--system-fonts','--example','liquid-glass-reference','--out',out],capture_output=True,check=True)
    return Image.open(out).convert('RGB').resize((400,300),Image.BOX)
def score(J):
    def rms(xs,ys):
        v=[(AL[(x,y)]-L(J.getpixel((x,y))))**2 for x in xs for y in ys]; return math.sqrt(sum(v)/len(v))
    a=rms(range(95,125),range(62,102))+rms(range(275,305),range(62,102))
    b=rms(range(95,125),range(182,222))+rms(range(275,305),range(182,222))
    c=rms(range(175,225),range(62,102))
    return a/2, b/2, c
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
