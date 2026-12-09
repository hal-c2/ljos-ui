# Ljós's material colour (backdrop::colour, then the fill), and variants of where saturation happens.
import math
def luma(c): return 0.299*c[0]+0.587*c[1]+0.114*c[2]
def tone(v,knee,slope,width):
    if slope>=1: return v
    lo,hi=knee-width/2,knee+width/2
    if v<=lo: return v
    if v>=hi: return knee+(v-knee)*slope
    x=v-lo; return v+(slope-1)*x*x/(2*width)
def to_lin(v): return v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4
def to_gam(v): 
    s=1 if v>=0 else -1; v=abs(v)
    return s*(v*12.92 if v<=0.0031308 else 1.055*v**(1/2.4)-0.055)
S2020=[[0.6274,0.3293,0.0433],[0.0691,0.9195,0.0114],[0.0164,0.0880,0.8956]]
S2P3=[[0.8225,0.1774,0.0],[0.0332,0.9669,0.0],[0.0171,0.0724,0.9108]]
def mul(M,c): return [sum(M[i][j]*c[j] for j in range(3)) for i in range(3)]
def inv(M):
    a,b,c=M[0];d,e,f=M[1];g,h,i=M[2]
    D=a*(e*i-f*h)-b*(d*i-f*g)+c*(d*h-e*g)
    return [[(e*i-f*h)/D,(c*h-b*i)/D,(b*f-c*e)/D],[(f*g-d*i)/D,(a*i-c*g)/D,(c*d-a*f)/D],[(d*h-e*g)/D,(b*g-a*h)/D,(a*e-b*d)/D]]
def saturate(c,s,space='srgb'):
    if space=='srgb':
        l=luma(c); return [l+(v-l)*s for v in c]
    M={'2020':S2020,'p3':S2P3}[space]
    w=[to_gam(v) for v in mul(M,[to_lin(v) for v in c])]
    l=luma(w); w=[l+(v-l)*s for v in w]
    return mul(inv(M),[to_lin(v) if v>=0 else -to_lin(-v) for v in w]) and [to_gam(v) for v in mul(inv(M),[to_lin(v) if v>=0 else -to_lin(-v) for v in w])]
def colour(c,m,space='srgb'):
    c=saturate(c,m['sat'],space)
    c=[max(0,v+m['bright']) for v in c]
    l=luma(c)
    if m['slope']<1 and l>0:
        k=tone(l,m['knee'],m['slope'],m['width'])/l; c=[v*k for v in c]
    f,a=m['fill'],m['fa']
    c=[v*(1-a)+f[i]*a for i,v in enumerate(c)]
    return tuple(round(min(1,max(0,v))*255) for v in c)
LIGHT=dict(sat=1.452,bright=0.35,knee=0.539,width=0.286,slope=0.534,fill=(1,1,1),fa=0.089)
DARK=dict(sat=1.405,bright=0.131,knee=0.581,width=0.05,slope=0.34,fill=(28/255,28/255,30/255),fa=0.25)
BARS={'yellow':'cccc66','green':'66cc66','cyan':'66cccc','blue':'6666cc'}
APPLE={'light':{'yellow':(233,235,124),'green':(142,246,142),'cyan':(135,242,243),'blue':None},
       'dark':{'yellow':(148,150,66),'green':(75,165,75),'cyan':(73,158,159),'blue':None}}
LJOS={'light':{'yellow':(230,229,127),'green':(141,247,141),'cyan':(135,240,240)},
      'dark':{'yellow':(149,145,66),'green':(77,167,78),'cyan':(72,159,160)}}
if __name__=='__main__':
    for look,m in (('light',LIGHT),('dark',DARK)):
        for k,h in BARS.items():
            c=[int(h[i:i+2],16)/255 for i in (0,2,4)]
            print(look,k,'model',colour(c,m),'ljos',LJOS[look].get(k),'apple',APPLE[look].get(k))

def lin3(c): return [to_lin(v) for v in c]
def gam3(c): return [to_gam(v) for v in c]
def oklab(c):
    r,g,b=lin3(c)
    l=0.4122214708*r+0.5363325363*g+0.0514459929*b
    m=0.2119034982*r+0.6806995451*g+0.1073969566*b
    s=0.0883024619*r+0.2817188376*g+0.6299787005*b
    l,m,s=[math.copysign(abs(v)**(1/3),v) for v in (l,m,s)]
    return [0.2104542553*l+0.7936177850*m-0.0040720468*s, 1.9779984951*l-2.4285922050*m+0.4505937099*s, 0.0259040371*l+0.7827717662*m-0.8086757660*s]
def from_oklab(L):
    L_,a,b=L
    l=L_+0.3963377774*a+0.2158037573*b; m=L_-0.1055613458*a-0.0638541728*b; s=L_-0.0894841775*a-1.2914855480*b
    l,m,s=l**3,m**3,s**3
    return gam3([4.0767416621*l-3.3077115913*m+0.2309699292*s,-1.2684380046*l+2.6097574011*m-0.3413193965*s,-0.0041960863*l-0.7034186147*m+1.7076147010*s])
def xyz(c):
    r,g,b=lin3(c); return [0.4124*r+0.3576*g+0.1805*b,0.2126*r+0.7152*g+0.0722*b,0.0193*r+0.1192*g+0.9505*b]
W=(0.95047,1.0,1.08883)
def lab(c):
    f=lambda t: t**(1/3) if t>0.008856 else 7.787*t+16/116
    X,Y,Z=[v/w for v,w in zip(xyz(c),W)]
    return [116*f(Y)-16,500*(f(X)-f(Y)),200*(f(Y)-f(Z))]
def from_lab(L):
    l,a,b=L; fy=(l+16)/116; fx=fy+a/500; fz=fy-b/200
    g=lambda t: t**3 if t**3>0.008856 else (t-16/116)/7.787
    X,Y,Z=[g(t)*w for t,w in zip((fx,fy,fz),W)]
    r=3.2406*X-1.5372*Y-0.4986*Z; gg=-0.9689*X+1.8758*Y+0.0415*Z; b=0.0557*X-0.2040*Y+1.0570*Z
    return gam3([r,gg,b])
_sat=saturate
def saturate(c,s,space='srgb'):
    if space=='oklab':
        L=oklab(c); return from_oklab([L[0],L[1]*s,L[2]*s])
    if space=='lab':
        L=lab(c); return from_lab([L[0],L[1]*s,L[2]*s])
    return _sat(c,s,space)
