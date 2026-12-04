import itertools, subprocess, sys, os
L=os.path.expanduser('~/ljos-mac-check/ljos-ui-942/target/release/ljos')
combos=list(itertools.product([0,2,4,8],[12,24,40],[0,0.15,0.3]))
os.makedirs('png',exist_ok=True)
for (lens,edge,rim) in combos:
    name=f'e_{lens}_{edge}_{rim}'
    open(f'{name}.qml','w').write(f'''import Ljos.Ui
import Ljos.Core
Item {{
    width: 400; height: 300
    EdgeBackdrop {{ anchors.fill: parent }}
    BackdropEffect {{
        x: 100; y: 75; width: 200; height: 150; radius: 28
        blur: 7.5; saturation: 1.6; brightness: 0.04
        fill: rgba(1, 1, 1, 0.38)
        lensing: {lens}; edge: {edge}; dispersion: 0; rim: {rim}
        shadowBlur: 0
    }}
}}
''')
    subprocess.run([L,'render','.','--entry',f'{name}.qml','--size','400x300','--settle','300','--out',f'png/{name}.png'],capture_output=True)
