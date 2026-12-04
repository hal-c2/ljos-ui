import glob, sys
from PIL import Image
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
D=(1,2,3,4,6,8,12,16,24,32)
def prof(path):
    im=Image.open(path).convert('RGB'); s=im.width/400
    g=lambda x,y: lum(im.getpixel((min(im.width-1,int(x*s)),min(im.height-1,int(y*s)))))
    cols=range(160,241,4)
    ref=sum(g(x,290) for x in cols)/len(cols); refu=sum(g(x,8) for x in cols)/len(cols)
    below=[sum(g(x,225+d+0.25) for x in cols)/len(cols)-ref for d in D]
    above=[sum(g(x,75-d-0.25) for x in cols)/len(cols)-refu for d in D]
    return below,above
for look in sys.argv[1:]:
    a=prof(look)
    res=sorted(((sum((x-y)**2 for i in (0,1) for x,y in zip(a[i],b[i]))**0.5,p,b) for p in glob.glob('spng/*.png') for b in [prof(p)]))
    print(look.split('/')[-1],'apple below',' '.join('%.1f'%v for v in a[0]),'| above',' '.join('%.1f'%v for v in a[1]))
    for e,p,b in res[:3]:
        print('  %5.1f'%e,p.split('/')[-1],'below',' '.join('%.1f'%v for v in b[0]),'| above',' '.join('%.1f'%v for v in b[1]))
