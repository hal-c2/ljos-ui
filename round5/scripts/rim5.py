# Round 5: the rim in device pixels at 2x. Apple's kit picture (2x) against Ljós grabbed at 2x.
import sys
from PIL import Image
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def load(p): im=Image.open(p).convert('RGB'); return im, im.width//400
def mid(im,s): return sum(lum(im.getpixel((200*s+dx, y))) for dx in range(-4,5) for y in range(120*s,180*s,2))/(9*len(range(120*s,180*s,2)))
def top(im,s,d): return sum(lum(im.getpixel((x,75*s+d))) for x in range(160*s,240*s))/(80*s)
def left(im,s,d): return sum(lum(im.getpixel((100*s+d,y))) for y in range(120*s,180*s))/(60*s)
def right(im,s,d): return sum(lum(im.getpixel((300*s-1-d,y))) for y in range(120*s,180*s))/(60*s)
pairs=[a.split('=') for a in sys.argv[1:]]
for name,path in pairs:
    im,s=load(path); m=mid(im,s)
    f=lambda g:' '.join('%+6.1f'%(g(im,s,d)-m) for d in range(4))
    print(f'{name:24} body {m:5.1f} | top {f(top)} | left {f(left)} | right {f(right)}')
print('(device pixels 0..3 inward from the edge, levels above the body)')
