# cross.py APPLE LJOS: the stripes' crossings of mid grey along the .clear glass's left band (row 80), points.
import sys
from PIL import Image
L=lambda c:0.299*c[0]+0.587*c[1]+0.114*c[2]
def crossings(p):
    im=Image.open(p).convert('RGB'); s=im.width/400
    y0,y1=int(75*s),int(85*s)
    xs=range(int(230*s),int(266*s))
    v=[sum(L(im.getpixel((x,y))) for y in range(y0,y1))/(y1-y0) for x in xs]
    mid=(max(v)+min(v))/2; out=[]
    for i in range(len(v)-1):
        if (v[i]-mid)*(v[i+1]-mid)<0:
            f=(mid-v[i])/(v[i+1]-v[i]); out.append(((xs[i]+f)+0.5)/s)
    return out
a,b=crossings(sys.argv[1]),crossings(sys.argv[2])
print('apple',' '.join('%.1f'%x for x in a)); print('ljos ',' '.join('%.1f'%x for x in b))
pairs=[(x,min(b,key=lambda y:abs(y-x))) for x in a]
print('max |Δ| %.2f, mean %.2f over %d'%(max(abs(x-y) for x,y in pairs),sum(abs(x-y) for x,y in pairs)/len(pairs),len(pairs)))
