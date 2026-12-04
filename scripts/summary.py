import re, sys
def parse(path):
    s=open(path).read(); out={}
    for sec in re.split(r'\n## ', s)[1:]:
        t=sec.split('\n')[0].strip()
        m=re.search(r'\| inside the glass \| ([\d.\-]+) \|', sec); o=re.search(r'\| outside it \| ([\d.\-]+) \|', sec)
        out[t]=(m.group(1) if m else '-', o.group(1) if o else '-')
    return out
a=parse(sys.argv[1]); b=parse(sys.argv[2])
for k in sorted(a):
    print(f'{k:22} inside {a[k][0]:>6} -> {b.get(k,("-","-"))[0]:>6} | outside {a[k][1]:>5} -> {b.get(k,("-","-"))[1]:>5}')
