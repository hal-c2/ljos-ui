import sys
from PIL import Image
bars=["cc6666","cc9966","cccc66","66cc66","66cccc","6666cc","9966cc","cc66cc"]
B=[tuple(int(h[i:i+2],16) for i in (0,2,4)) for h in bars]
def mask(path):
    im=Image.open(path).convert('RGB'); s=im.width/480
    im=im.resize((480,360),Image.BILINEAR)
    m=[[0]*480 for _ in range(360)]
    for y in range(360):
        for x in range(480):
            c=im.getpixel((x,y)); b=B[min(7,x//60)]
            if sum(abs(c[i]-b[i]) for i in range(3))>30: m[y][x]=1
    return m
def box(m,x0,y0,x1,y1):
    xs=[x for y in range(y0,y1) for x in range(x0,x1) if m[y][x]]; ys=[y for y in range(y0,y1) for x in range(x0,x1) if m[y][x]]
    return (min(xs),min(ys),max(xs)+1,max(ys)+1) if xs else None
regions={'buttons row':(0,15,480,65),'switch+label':(0,75,300,130),'slider':(0,130,300,175),'segmented':(0,180,320,235),'toolbar':(0,245,320,310)}
for look in sys.argv[2:]:
  for app in ['apple','ljos']:
    m=mask(f'{sys.argv[1]}/{app}/controls-{look}.png')
    print(look,app, {k:box(m,*v) for k,v in regions.items()})
