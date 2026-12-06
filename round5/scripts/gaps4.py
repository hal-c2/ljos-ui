import sys
from PIL import Image
def lum(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
for run in sys.argv[1:]:
  for look in ['light','dark']:
    for app in ['apple','ljos']:
        im=Image.open(f'{run}/{app}/container-{look}.png').convert('RGB'); s=im.width/400
        out=[]
        for name,yc in (('20',82),('4',202)):
            # mean grey across the gap column x 196-204 at the pair's middle rows, and the
            # vertical extent of the bridge at x=200: rows whose grey differs from the stripes' mean
            # band beneath by more than the stripes' own swing (glass smooths stripes: use row std).
            g=sum(lum(im.getpixel((int(x*s),int(y*s)))) for x in range(196,205) for y in range(yc-8,yc+9))/(9*17)
            # stripes are 4 px: a column of glass is smooth, bare stripes swing. Smoothness per row at x 199-201
            rows=[]
            for yy in range(int((yc-30)*s),int((yc+30)*s)):
                v=[lum(im.getpixel((int(x*s),yy))) for x in (197,198,199,200,201,202,203)]
                rows.append(max(v)-min(v))
            # the stripes run vertically? measure along x within the row: smooth (<40) means glass
            smooth=[i for i,r in enumerate(rows) if r<40]
            h=(len(smooth))/s
            out.append(f'gap{name}: grey {g:5.1f} bridge h {h:4.1f}')
        print(f'{run.split("/")[-1]:8} {look:5} {app:5} ', ' | '.join(out))
