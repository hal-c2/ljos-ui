import sys, os
from PIL import Image, ImageDraw, ImageFont
OUT=sys.argv[1]; DST=sys.argv[2]
try: font=ImageFont.truetype('/System/Library/Fonts/Supplemental/Arial.ttf',16)
except Exception: font=ImageFont.load_default()
def row(path,label):
    im=Image.open(path).convert('RGB')
    bar=Image.new('RGB',(im.width,24),(32,32,32)); ImageDraw.Draw(bar).text((8,3),label,fill=(240,240,240),font=font)
    c=Image.new('RGB',(im.width,im.height+24)); c.paste(bar,(0,0)); c.paste(im,(0,24)); return c
for s in ['stripes','edge','ramp','colors','container','sizes','variants','controls','heights']:
    rows=[]
    for pas,nm in [('clear','Clear'),('tinted','Tinted')]:
        for look in ['light','dark']:
            p=f'{OUT}/{pas}/diff/{s}-{look}.diff.png'
            if os.path.exists(p): rows.append(row(p,f'{s} · {look} · {nm} · 9cdb38a38   —   Apple | Ljós | ΔE×8'))
    W=max(r.width for r in rows); H=sum(r.height for r in rows)
    m=Image.new('RGB',(W,H)); y=0
    for r in rows: m.paste(r,(0,y)); y+=r.height
    m.save(f'{DST}/{s}.png', optimize=True)
print('ok')
