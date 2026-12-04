import sys, os
from PIL import Image, ImageDraw, ImageFont
OUT=sys.argv[1]; DST=sys.argv[2]
os.makedirs(DST,exist_ok=True)
try: font=ImageFont.truetype('/System/Library/Fonts/Supplemental/Arial.ttf',18)
except Exception: font=ImageFont.load_default()
def row(path,label):
    im=Image.open(path).convert('RGB')
    bar=Image.new('RGB',(im.width,28),(32,32,32)); d=ImageDraw.Draw(bar); d.text((8,4),label,fill=(240,240,240),font=font)
    c=Image.new('RGB',(im.width,im.height+28)); c.paste(bar,(0,0)); c.paste(im,(0,28)); return c
for pas,scenes in [('clear',['stripes','edge','ramp','colors','container','sizes','variants','controls','heights']),('tinted',['stripes','edge','ramp','colors','container','sizes','variants'])]:
    for s in scenes:
        rows=[]
        for look in ['light','dark']:
            for kind,lab in [(pas,'now (176e7d21e)'),(pas+'-proposed','proposed numbers')]:
                p=f'{OUT}/{kind}/diff/{s}-{look}.diff.png'
                if os.path.exists(p): rows.append(row(p,f'{s} · {look} · {"Tinted" if pas=="tinted" else "Clear"} · {lab}   —   Apple | Ljós | ΔE×8'))
        W=max(r.width for r in rows); H=sum(r.height for r in rows)
        m=Image.new('RGB',(W,H),(0,0,0)); y=0
        for r in rows: m.paste(r,(0,y)); y+=r.height
        m.save(f'{DST}/{s}-{pas}.png', optimize=True)
print('ok')
