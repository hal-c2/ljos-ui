import os, sys, subprocess
R=os.environ['TMPDIR']+'/r8/runs'
runs=[('0','clear'),('0.25','tint-0.25'),('0.5','tint-0.5'),('0.75','tint-0.75'),('1','tinted')]
import re
def items(run):
    out=subprocess.run([sys.executable,os.path.dirname(__file__)+'/items.py',f'{R}/{run}'],capture_output=True,text=True).stdout
    d={}
    for line in out.splitlines()[1:]:
        m=re.match(r'(.{44}) light\s+(\S+)\s+dark\s+(\S+)',line)
        if m: d[m.group(1).strip()]=(m.group(2),m.group(3))
    return d
def med(run):
    out=subprocess.run([sys.executable,os.path.dirname(__file__)+'/measure.py',f'{R}/{run}'],capture_output=True,text=True).stdout
    d={}
    for m in re.finditer(r'  (light|dark)\s+(apple|ljos)\s+gain ([\d.]+) offset ([\d.]+)',out): d[(m.group(1),m.group(2))]=f'{m.group(3)}b+{float(m.group(4)):.0f}'
    sig={}
    for m in re.finditer(r"  (light|dark)\s+(apple|ljos)\s+\['([\d.]+|-)', '([\d.]+|-)', '([\d.]+|-)'\]",out):
        sig[(m.group(1),m.group(2))]='/'.join(m.group(i) for i in (3,4,5))
    return d,sig
keys=['stripes 200x150 mean grey','large panel (sizes 160x180) mean grey','medium (sizes 168x44) mean grey','small (sizes 64x24) mean grey','container 20-left mean grey','container gap 20 (x 196-204) mean grey','ramp small capsules: grey = gain·b + off','colors under glass, bar #6666cc rgb']
rows={}
for t,run in runs:
    if not os.path.exists(f'{R}/{run}/apple/colors-dark.png') or not os.path.exists(f'{R}/{run}/ljos/colors-dark.png'): continue
    it=items(run); d,sig=med(run)
    rows[t]=(it,d,sig)
for look,i in (('light',0),('dark',1)):
    print(f'### {look} (Apple/Ljós)')
    print('| measure | '+' | '.join(f'tint {t}' for t in rows)+' |'); print('|---|'+'---|'*len(rows))
    for k in keys: print(f'| {k} | '+' | '.join(rows[t][0].get(k,('-','-'))[i] for t in rows)+' |')
    print('| medium 200x150 gain·b+offset (colors) | '+' | '.join(rows[t][1].get((look,'apple'),'-')+' / '+rows[t][1].get((look,'ljos'),'-') for t in rows)+' |')
    print('| blur σ 200x150 (3 steps) | '+' | '.join(rows[t][2].get((look,'apple'),'-')+' / '+rows[t][2].get((look,'ljos'),'-') for t in rows)+' |')
    print()
