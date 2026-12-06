import re,sys,os
def parse(p):
    d={}; cur=None
    for line in open(p):
        m=re.match(r'^## (\w+) \((light|dark)\)',line)
        if m: cur=(m.group(1),m.group(2)); continue
        m=re.match(r'^\| (inside the glass|outside it) \| ([\d.]+) \|',line)
        if m and cur: d.setdefault(cur,{})[m.group(1)]=float(m.group(2))
    return d
R4=os.environ['TMPDIR']+'/r5/runs'; R5=os.environ['TMPDIR']+'/r6/runs'
scenes=['stripes','edge','ramp','colors','container','sizes','variants','controls','heights']
print('| scene | Clear r4 → r5 (light / dark) | Tinted r4 → r5 (light / dark) |'); print('|---|---|---|')
for s in scenes:
    cells=[]
    for run in ['clear','tinted']:
        a=parse(f'{R4}/{run}/report.md'); b=parse(f'{R5}/{run}/report.md')
        k='outside it' if s in ('controls','heights') else 'inside the glass'
        f=lambda d,l: d.get((s,l),{}).get(k)
        cells.append(' / '.join(f'{f(a,l):.2f} → **{f(b,l):.2f}**' for l in ('light','dark')))
    print(f'| {s}{" (outside)" if s in ("controls","heights") else ""} | '+' | '.join(cells)+' |')
