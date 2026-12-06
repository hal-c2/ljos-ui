# Round 3: the items the Linux comparison names, measured on the Mac's pictures.
import sys
from PIL import Image
OUT=sys.argv[1]
W={'sizes':640,'controls':480,'heights':400}
def load(app,name):
    im=Image.open(f'{OUT}/{app}/{name}.png').convert('RGB')
    return im, im.width/W.get(name.split('-')[0],400)
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def area(im,s,x0,y0,x1,y1,f=lum):
    xs=range(int(x0*s),int(x1*s)); ys=range(int(y0*s),int(y1*s))
    v=[f(im.getpixel((x,y))) for y in ys for x in xs]; return sum(v)/len(v)
def rgb(im,s,x0,y0,x1,y1):
    return tuple(round(area(im,s,x0,y0,x1,y1,lambda c,i=i:c[i])) for i in range(3))
apps=['apple','ljos']
def row(title,f):
    out=[]
    for look in ['light','dark']:
        out.append('/'.join(f(a,look) for a in apps))
    print(f'{title:44} light {out[0]:>16}   dark {out[1]:>16}')
print('(each cell: Apple/Ljós)')
# 1 rim: top edge of the 200x150 glass in the edge scene, x 160-240, the first logical row, minus the body 10-20 px in
def rim(a,look,dev=False):
    im,s=load(a,f'edge-{look}'); body=area(im,s,160,95,240,105)
    if dev:  # the top device pixel row of the glass
        y=int(75*s); v=sum(lum(im.getpixel((x,y))) for x in range(int(160*s),int(240*s)))/int(80*s); return '%.0f'%(v-body)
    return '%.0f'%(area(im,s,160,75,240,76)-body)
row('rim: edge row minus body (logical px)',rim)
row('rim: top device pixel minus body',lambda a,l:rim(a,l,True))
for d in (1,2):
    row(f'rim: logical row {d} in minus body',lambda a,l,d=d:(lambda im_s:'%.0f'%(area(*im_s,160,75+d,240,76+d)-area(*im_s,160,95,240,105)))(load(a,f'edge-{l}')))
# 2 shadow: colors scene, 1 px below the 200x150 glass vs the bar far below
def shadow(a,look,d):
    im,s=load(a,f'colors-{look}'); ref=area(im,s,160,288,240,292)
    return '%.1f'%(area(im,s,160,225+d,240,226+d)-ref)
for d in (1,4,8,16,32): row(f'shadow: {d} px below',lambda a,l,d=d:shadow(a,l,d))
# 3 large panel grey: sizes scene large region interior
row('large panel (sizes 160x180) mean grey',lambda a,l:(lambda im,s:'%.0f'%area(im,s,452,80,572,220))(*load(a,f'sizes-{l}')))
row('medium (sizes 168x44) mean grey',lambda a,l:(lambda im,s:'%.0f'%area(im,s,204,138,332,162))(*load(a,f'sizes-{l}')))
row('small (sizes 64x24) mean grey',lambda a,l:(lambda im,s:'%.0f'%area(im,s,50,144,94,156))(*load(a,f'sizes-{l}')))
row('stripes 200x150 mean grey',lambda a,l:(lambda im,s:'%.0f'%area(im,s,130,100,270,200))(*load(a,f'stripes-{l}')))
# 4 container capsules
for nm,(x0,y0) in {'20-left':(95,60),'20-right':(205,60),'4-left':(95,180),'4-right':(205,180)}.items():
    row(f'container {nm} mean grey',lambda a,l,x0=x0,y0=y0:(lambda im,s:'%.0f'%area(im,s,x0+20,y0+10,x0+80,y0+34))(*load(a,f'container-{l}')))
row('container gap 20 (x 196-204) mean grey',lambda a,l:(lambda im,s:'%.0f'%area(im,s,196,70,204,94))(*load(a,f'container-{l}')))
# 6 colours: the 200x150 glass over each bar, centre 20 px wide
bars=["cc6666","cc9966","cccc66","66cc66","66cccc","6666cc","9966cc","cc66cc"]
for i in range(2,6):
    xc=i*50+25
    row(f'colors under glass, bar #{bars[i]} rgb',lambda a,l,xc=xc:(lambda im,s:'%d,%d,%d'%rgb(im,s,xc-10,130,xc+10,170))(*load(a,f'colors-{l}')))
# ramp: small capsules gain/offset (rows of the ramp scene)
def ramp(a,look):
    im,s=load(a,f'ramp-{look}'); pts=[]
    for y,x0,n in ((110,8,12),(170,24,11)):
        for k in range(n):
            x=x0+32*k
            beneath=area(im,s,x+4,y-34,x+9,y-24); g=area(im,s,x+4,y+6,x+9,y+16)
            pts.append((beneath,g))
    mx=sum(p[0] for p in pts)/len(pts); my=sum(p[1] for p in pts)/len(pts)
    k=sum((p[0]-mx)*(p[1]-my) for p in pts)/sum((p[0]-mx)**2 for p in pts)
    return '%.2f·b+%.0f'%(k,my-k*mx)
row('ramp small capsules: grey = gain·b + off',ramp)
