import sys, math
from PIL import Image
OUT=sys.argv[1]
def load(app, name):
    im=Image.open(f'{OUT}/{app}/{name}.png').convert('RGB')
    s=im.width/ (640 if name.startswith('sizes') else 480 if name.startswith('controls') else 400)
    return im, s
def px(im,s,x,y):  # logical coords (float ok) -> rgb at device pixel
    return im.getpixel((min(im.width-1,int(x*s)),min(im.height-1,int(y*s))))
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def rowavg(im,s,x,y0,y1,ch=None):
    vals=[]
    for yy in range(int(y0*s),int(y1*s)):
        c=im.getpixel((min(im.width-1,int(x*s)),yy)); vals.append(lum(c) if ch is None else c[ch])
    return sum(vals)/len(vals)
def erf_sigma(im,s,xe,ch,y0=140,y1=160):
    # 10-90 width of the step at logical x=xe, in logical px -> sigma = w/2.563
    xs=[xe-15+i/ s for i in range(int(30*s))]
    v=[rowavg(im,s,x,y0,y1,ch) for x in xs]
    lo=sum(v[:int(3*s)])/int(3*s); hi=sum(v[-int(3*s):])/int(3*s)
    if abs(hi-lo)<5: return None
    f=[(t-lo)/(hi-lo) for t in v]
    def cross(th):
        for i in range(1,len(f)):
            if (f[i-1]-th)*(f[i]-th)<=0 and f[i]!=f[i-1]:
                return xs[i-1]+(th-f[i-1])/(f[i]-f[i-1])*(xs[i]-xs[i-1])
    a,b=cross(0.1),cross(0.9)
    return abs(b-a)/2.563 if a and b else None
print('== blur sigma from colour-bar steps inside the 200x150 glass (colors scene), logical px')
for look in ['light','dark']:
    for app in ['apple','ljos']:
        im,s=load(app,f'colors-{look}')
        sig=[erf_sigma(im,s,150,0),erf_sigma(im,s,200,2),erf_sigma(im,s,250,1)]
        print(f'  {look:5} {app:5}', ['%.2f'%x if x else '-' for x in sig])
print('== medium (200x150) luminance gain/offset from the four bars beneath (colors scene, centres)')
bars=["cc6666","cc9966","cccc66","66cc66","66cccc","6666cc","9966cc","cc66cc"]
for look in ['light','dark']:
    for app in ['apple','ljos']:
        im,s=load(app,f'colors-{look}')
        pts=[]
        for i in (2,3,4,5):
            xc=i*50+25; b=tuple(int(bars[i][k:k+2],16) for k in (0,2,4))
            g=sum(lum(px(im,s,xc+dx,150+dy)) for dx in range(-8,9,2) for dy in range(-20,21,4))/ (9*11)
            pts.append((lum(b),g))
        n=len(pts); mx=sum(p[0] for p in pts)/n; my=sum(p[1] for p in pts)/n
        k=sum((p[0]-mx)*(p[1]-my) for p in pts)/sum((p[0]-mx)**2 for p in pts); off=my-k*mx
        print(f'  {look:5} {app:5} gain {k:.2f} offset {off:.1f}')
print('== edge scene: lift profile along the left edge (levels above the middle), rows 120-180')
for look in ['light','dark']:
    for app in ['apple','ljos']:
        im,s=load(app,f'edge-{look}')
        mid=rowavg(im,s,200,120,180)
        prof=[rowavg(im,s,100+d+0.25,120,180)-mid for d in (0,1,2,3,4,6,8,10,12,16,20,24,30,40)]
        print(f'  {look:5} {app:5} mid {mid:5.1f} |', ' '.join('%5.1f'%p for p in prof))
print('   depth px:              ', ' '.join('%5d'%d for d in (0,1,2,3,4,6,8,10,12,16,20,24,30,40)))
print('== edge scene: right edge over black (rim), levels above the middle, depth from x=300 inward')
for look in ['light','dark']:
    for app in ['apple','ljos']:
        im,s=load(app,f'edge-{look}')
        mid=rowavg(im,s,200,120,180)
        prof=[rowavg(im,s,300-d-0.25,120,180)-mid for d in (0,0.5,1,1.5,2,3,4,6,8,12)]
        top=[ (sum(lum(px(im,s,x,75+d+0.25)) for x in range(160,240,4))/20)-mid for d in (0,0.5,1,1.5,2,3,4,6,8,12)]
        bot=[ (sum(lum(px(im,s,x,225-d-0.25)) for x in range(160,240,4))/20)-mid for d in (0,0.5,1,1.5,2,3,4,6,8,12)]
        print(f'  {look:5} {app:5} right', ' '.join('%5.1f'%p for p in prof), '| top', ' '.join('%5.1f'%p for p in top), '| bottom', ' '.join('%5.1f'%p for p in bot))
print('   depth px:', ' '.join('%5s'%d for d in (0,0.5,1,1.5,2,3,4,6,8,12)))
print('== shadow under the 200x150 glass (colors scene): luminance change vs. the bar far below, per px below the bottom edge (y=225); and above the top (y=75)')
for look in ['light','dark']:
    for app in ['apple','ljos']:
        im,s=load(app,f'colors-{look}')
        cols=range(160,241,4)
        ref=sum(lum(px(im,s,x,290)) for x in cols)/len(cols)
        below=[sum(lum(px(im,s,x,225+d+0.25)) for x in cols)/len(cols)-ref for d in (1,2,3,4,6,8,12,16,24,32)]
        refu=sum(lum(px(im,s,x,8)) for x in cols)/len(cols)
        above=[sum(lum(px(im,s,x,75-d-0.25)) for x in cols)/len(cols)-refu for d in (1,2,3,4,6,8,12,16,24,32)]
        print(f'  {look:5} {app:5} below', ' '.join('%6.1f'%p for p in below), '| above', ' '.join('%6.1f'%p for p in above))
print('   px out:          ', ' '.join('%6d'%d for d in (1,2,3,4,6,8,12,16,24,32)))
print('== corner: edge scene top-right corner (300,75), r=28; where the glass ends along the 45-degree diagonal (px from the corner point)')
for look in ['light','dark']:
    for app in ['apple','ljos']:
        im,s=load(app,f'edge-{look}')
        mid=lum(px(im,s,200,150))
        t=0; found=None
        while t<20:
            v=lum(im.getpixel((int((300-t)*s),int((75+t)*s))))
            if v>mid*0.5: found=t; break
            t+=1/s
        print(f'  {look:5} {app:5} glass from {found:.2f} px along each axis (circular r28: {28*(1-1/math.sqrt(2)):.2f})')
