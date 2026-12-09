# The yellow bar: centre colour, and g-r along row 150 (x 101..199) RMS against Apple; also the cyan/blue seam.
import sys, math, os
from PIL import Image
T=os.environ['TMPDIR']
def load(p):
    im=Image.open(p).convert('RGB')
    return im.resize((400,300),Image.BOX) if im.width!=400 else im
def centre(im,x,y=150):
    px=[im.getpixel((x+dx,y+dy)) for dx in range(-3,4) for dy in range(-10,11)]
    return tuple(round(sum(q[i] for q in px)/len(px)) for i in range(3))
def gr(im,xs): return [sum(im.getpixel((x,y))[1]-im.getpixel((x,y))[0] for y in range(140,161,4))/6 for x in xs]
def g(im,xs): return [sum(im.getpixel((x,y))[1] for y in range(140,161,4))/6 for x in xs]
for d in sys.argv[1:]:
    tag='clear' if '/clear' in d else 'tinted'
    out=[]
    for look in ('light','dark'):
        A=load(f'{T}/r10/runs/{tag}/apple/colors-{look}.png'); J=load(f'{d}/ljos/colors-{look}.png')
        xs=range(101,200); a=gr(A,xs); j=gr(J,xs)
        r1=math.sqrt(sum((p-q)**2 for p,q in zip(a,j))/len(a))
        xs2=range(212,289); a2=g(A,xs2); j2=g(J,xs2)
        r2=math.sqrt(sum((p-q)**2 for p,q in zip(a2,j2))/len(a2))
        out.append(f'{look}: yellow {centre(J,125)} vs {centre(A,125)}, g-r RMS {r1:.1f}, seam G RMS {r2:.1f}')
    print(os.path.basename(d),' | '.join(out))
