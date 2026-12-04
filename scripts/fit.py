import glob, sys
from PIL import Image
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def prof(path):
    im=Image.open(path).convert('RGB'); s=im.width/400
    def rowavg(x,y0,y1): 
        v=[lum(im.getpixel((min(im.width-1,int(x*s)),yy))) for yy in range(int(y0*s),int(y1*s))]; return sum(v)/len(v)
    def colavg(y,x0,x1):
        v=[lum(im.getpixel((xx,min(im.height-1,int(y*s))))) for xx in range(int(x0*s),int(x1*s),2)]; return sum(v)/len(v)
    mid=rowavg(200,120,180)
    D=(0,1,2,3,4,6,8,10,12,16,20,24,30,40)
    left=[rowavg(100+d+0.25,120,180)-mid for d in D]
    R=(0,0.5,1,1.5,2,3,4,6)
    right=[rowavg(300-d-0.25,120,180)-mid for d in R]
    top=[colavg(75+d+0.25,160,240)-mid for d in R]
    bot=[colavg(225-d-0.25,160,240)-mid for d in R]
    return mid,left,right,top,bot
a=prof(sys.argv[1])
res=[]
for p in glob.glob('png/*.png'):
    b=prof(p)
    err=sum((x-y)**2 for x,y in zip(a[1][1:],b[1][1:]))+sum((x-y)**2 for i in (2,3,4) for x,y in zip(a[i],b[i]))
    res.append((err**0.5,p,b))
res.sort()
print('apple', 'mid %.0f'%a[0],'left',' '.join('%.0f'%v for v in a[1]),'| right',' '.join('%.0f'%v for v in a[2]),'| top',' '.join('%.0f'%v for v in a[3]),'| bot',' '.join('%.0f'%v for v in a[4]))
for e,p,b in res[:6]+res[-2:]:
    print('%6.1f'%e, p.split('/')[-1], 'mid %.0f'%b[0],'left',' '.join('%.0f'%v for v in b[1]),'| right',' '.join('%.0f'%v for v in b[2]),'| top',' '.join('%.0f'%v for v in b[3]),'| bot',' '.join('%.0f'%v for v in b[4]))
