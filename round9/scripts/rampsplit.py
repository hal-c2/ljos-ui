import sys, math, json, os
sys.path.insert(0, os.path.expanduser('~/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference'))
import diff
from PIL import Image
sc=json.load(open(os.path.expanduser('~/ljos-mac-check/ljos-ui-942/tools/liquid-glass-reference/scenes.json')))['ramp']['grid']
for d in sys.argv[1:]:
  for look in ('light','dark'):
    A=Image.open(f'{d}/apple/ramp-{look}.png').convert('RGB').resize((400,300),Image.BOX)
    J=Image.open(f'{d}/ljos/ramp-{look}.png').convert('RGB').resize((400,300),Image.BOX)
    body=[];label=[]; rows=[]
    for r in sc['rows']:
      for i in range(r['count']):
        x0=r['x0']+i*r['pitch']; y0=r['y']
        cx,cy=x0+sc['w']/2,y0+sc['h']/2
        for y in range(y0+1,y0+sc['h']-1):
          for x in range(x0+1,x0+sc['w']-1):
            # inside the capsule
            rr=sc['radius']; dx=max(abs(x+0.5-cx)-(sc['w']/2-rr),0); dy=max(abs(y+0.5-cy)-(sc['h']/2-rr),0)
            if dx*dx+dy*dy>(rr-1)**2: continue
            e=diff.delta_e(A.getpixel((x,y)),J.getpixel((x,y)))
            (label if abs(x+0.5-cx)<6 and abs(y+0.5-cy)<8 else body).append(e)
    m=lambda v:sum(v)/len(v)
    print(os.path.basename(d),look,'body %.2f label %.2f'%(m(body),m(label)))
