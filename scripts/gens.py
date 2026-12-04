import itertools, subprocess, os
L=os.path.expanduser('~/ljos-mac-check/ljos-ui-942/target/release/ljos')
os.makedirs('spng',exist_ok=True)
for (b,a,o) in itertools.product([14,22,30,40],[0.10,0.14,0.20],[2,5,8]):
    name=f's_{b}_{a}_{o}'
    open(f'{name}.qml','w').write(f'''import Ljos.Ui
import Ljos.Core
Item {{
    width: 400; height: 300
    BarsBackdrop {{ anchors.fill: parent }}
    BackdropEffect {{
        x: 100; y: 75; width: 200; height: 150; radius: 28
        blur: 7.5; saturation: 1.6; brightness: 0.04
        fill: rgba(1, 1, 1, 0.38)
        lensing: 2; edge: 12; dispersion: 0; rim: 0.15
        shadowBlur: {b}; shadowColor: rgba(0, 0, 0, {a}); shadowOffsetY: {o}
    }}
}}
''')
    subprocess.run([L,'render','.','--entry',f'{name}.qml','--size','400x300','--settle','300','--out',f'spng/{name}.png'],capture_output=True)
