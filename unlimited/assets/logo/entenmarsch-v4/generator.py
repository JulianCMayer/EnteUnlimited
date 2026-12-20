import math
GOLD='#FFC61A'; BELLY='#FFE485'; WING='#F0A800'; DK='#2a2118'; BILL='#F2622A'
def duck(x,y,s,kind,color=None,tilt=0,step=False):
    if kind=='dot':
        return f'<ellipse cx="{x:.1f}" cy="{y-26*s*2:.1f}" rx="{20*s*2:.1f}" ry="{15*s*2:.1f}" fill="{GOLD}" opacity=".6"/>'
    G=color or GOLD
    # silhouette shapes (drawn twice: outline then fill)
    shapes=(f'<path d="M-38,-44 L-70,-66 Q-62,-40 -50,-24Z"/>'
            f'<ellipse cx="-6" cy="-32" rx="44" ry="27"/>'
            f'<path d="M14,-44 C26,-52 20,-62 24,-70 L44,-68 C46,-56 42,-46 40,-36Z"/>'
            f'<circle cx="32" cy="-74" r="21"/>')
    o=f'<ellipse cx="0" cy="2" rx="46" ry="6" fill="#000" opacity=".12"/>'
    # legs
    LG='M-8,-8 L-10,-1 M16,-10 L56,-26' if step else 'M-8,-8 L-10,-1 M14,-8 L16,-1'
    FT='M-18,0 Q-6,-5 4,0Z M50,-24 Q64,-33 82,-24Z' if step else 'M-18,0 Q-6,-5 4,0Z M6,2 Q18,-4 28,2Z'
    o+=(f'<path d="{LG}" stroke="{DK}" stroke-width="9" stroke-linecap="round"/>'
        f'<path d="{LG}" stroke="{BILL}" stroke-width="4.5" stroke-linecap="round"/>'
        f'<path d="{FT}" fill="{BILL}" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/>')
    o+=f'<g fill="{DK}" stroke="{DK}" stroke-width="9" stroke-linejoin="round">{shapes}</g>'
    o+=f'<g fill="{G}">{shapes}</g>'
    o+=f'<ellipse cx="-4" cy="-24" rx="32" ry="15" fill="{BELLY}" opacity=".9"/>'
    # wing
    o+=f'<path d="M-40,-46 C-22,-60 6,-52 14,-34 C0,-18 -30,-20 -40,-46Z" fill="{WING}" stroke="{DK}" stroke-width="2.8" stroke-linejoin="round"/>'
    o+=f'<path d="M-30,-40 q10,6 24,2" fill="none" stroke="{DK}" stroke-width="2" stroke-linecap="round" opacity=".6"/>'
    # bill
    o+=f'<path d="M48,-72 C62,-76 72,-68 68,-62 C62,-56 50,-58 46,-62Z" fill="{BILL}" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/>'
    o+=f'<path d="M48,-64 Q58,-64 68,-65" fill="none" stroke="{DK}" stroke-width="1.8" opacity=".7"/>'
    # eyes (two)
    o+=(f'<circle cx="26" cy="-80" r="4.6" fill="{DK}"/><circle cx="27.5" cy="-81.5" r="1.6" fill="#fff"/>'
        f'<circle cx="42" cy="-80" r="4.2" fill="{DK}"/><circle cx="43.3" cy="-81.3" r="1.5" fill="#fff"/>')
    o+=f'<circle cx="20" cy="-68" r="4" fill="#F4803A" opacity=".5"/>'
    a=''
    if kind=='it':
        a=(f'<circle cx="26" cy="-80" r="9.5" fill="#fff" fill-opacity=".3" stroke="{DK}" stroke-width="3.2"/><circle cx="43" cy="-80" r="9" fill="#fff" fill-opacity=".3" stroke="{DK}" stroke-width="3.2"/>'
           f'<path d="M35,-81 h0.5" stroke="{DK}" stroke-width="3"/><path d="M16,-82 L6,-86" stroke="{DK}" stroke-width="3" stroke-linecap="round"/>'
           f'<path d="M24,-52 l-8,-6 l2,12z M24,-52 l8,-6 l-2,12z" fill="#b8002a" stroke="{DK}" stroke-width="2"/>'
           f'<path d="M24,-52 l-5,0 l-2,26 l9,6 l9,-6 l-2,-26z" fill="#1f2a44" stroke="{DK}" stroke-width="2.5" stroke-linejoin="round"/>')
        a=(f'<circle cx="26" cy="-80" r="9.5" fill="#fff" fill-opacity=".3" stroke="{DK}" stroke-width="3.2"/><circle cx="43" cy="-80" r="9" fill="#fff" fill-opacity=".3" stroke="{DK}" stroke-width="3.2"/>'
           f'<path d="M35,-80 h0.5" stroke="{DK}" stroke-width="3"/><path d="M16,-82 L6,-86" stroke="{DK}" stroke-width="3" stroke-linecap="round"/>'
           f'<path d="M30,-52 l-9,-5 v10z M30,-52 l9,-5 v10z" fill="#222" stroke="{DK}" stroke-width="2" stroke-linejoin="round"/>'
           f'<path d="M30,-51 l-4,0 l-3,26 l7,6 l7,-6 l-3,-26z" fill="#222" stroke="{DK}" stroke-width="2" stroke-linejoin="round" transform="translate(-4,0) scale(1)"/>')
    elif kind=='opa':
        a=(f'<path d="M20,-90 l-2,-8 q8,-4 14,0 q6,-2 10,4 q-10,4 -22,4z" fill="#eee" stroke="{DK}" stroke-width="2.5" stroke-linejoin="round" transform="translate(-4,-8)" />'
           f'<path d="M20,-88 q8,-4 14,-1 M38,-88 q6,-3 10,0" stroke="#eee" stroke-width="4" stroke-linecap="round" fill="none"/>'
           f'<path d="M46,-62 q8,6 16,0 q-6,10 -16,6z" fill="#f2f2f2" stroke="{DK}" stroke-width="2"/>'
           f'<path d="M52,0 L52,-40 q0,-14 -13,-14 q-9,0 -9,9" fill="none" stroke="{DK}" stroke-width="9" stroke-linecap="round"/>'
           f'<path d="M52,0 L52,-40 q0,-14 -13,-14 q-9,0 -9,9" fill="none" stroke="#9a5a22" stroke-width="4.5" stroke-linecap="round"/>')
    elif kind=='oma':
        a=(f'<circle cx="16" cy="-102" r="11" fill="#d9d9e2" stroke="{DK}" stroke-width="3"/><path d="M10,-98 q6,4 12,0" stroke="{DK}" stroke-width="1.5" fill="none"/>'
           f'<path d="M14,-92 q10,-6 24,-2" stroke="#d9d9e2" stroke-width="6" stroke-linecap="round" fill="none"/>'
           f'<circle cx="26" cy="-80" r="8.5" fill="#fff" fill-opacity=".3" stroke="{DK}" stroke-width="2.8"/><circle cx="43" cy="-80" r="8" fill="#fff" fill-opacity=".3" stroke="{DK}" stroke-width="2.8"/><path d="M34,-80 h1" stroke="{DK}" stroke-width="2.5"/>'
           f'<path d="M-44,-48 C-30,-66 8,-60 20,-40 C4,-14 -34,-18 -44,-48Z" fill="#c2407a" stroke="{DK}" stroke-width="3" stroke-linejoin="round" opacity=".95"/>'
           f'<path d="M-34,-44 q16,-10 36,2" fill="none" stroke="#f3b6d1" stroke-width="2.5" stroke-dasharray="2 5" stroke-linecap="round"/>'
           +''.join(f'<circle cx="{20+12*math.sin(i*0.5)}" cy="{-56+i*3}" r="3.2" fill="#fff" stroke="{DK}" stroke-width="1.2"/>' for i in range(0,1)))
        a+=''.join(f'<circle cx="{14+i*5}" cy="{-52+ (6 if 0<i<4 else 3)}" r="2.8" fill="#fff" stroke="{DK}" stroke-width="1"/>' for i in range(5))
    elif kind=='mama':
        a=(f'<path d="M14,-96 q-8,-12 6,-14 q8,0 6,10 q10,-10 18,-2 q4,8 -8,8 q-8,2 -12,-4z" fill="#d32f5a" stroke="{DK}" stroke-width="2.6" stroke-linejoin="round"/><circle cx="26" cy="-98" r="4" fill="#ffd54a" stroke="{DK}" stroke-width="2"/>'
           f'<path d="M12,-50 q10,6 22,0" stroke="#fff" stroke-width="3" stroke-dasharray="1 4.5" stroke-linecap="round" fill="none"/>')
    elif kind=='kind':
        a=(f'<path d="M10,-92 q18,-18 36,0z" fill="#3aa0e6" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/><circle cx="28" cy="-110" r="4" fill="#e63946" stroke="{DK}" stroke-width="2"/>'
           f'<path d="M-4,-52 L-14,-130" stroke="{DK}" stroke-width="2.4"/><ellipse cx="-16" cy="-146" rx="17" ry="20" fill="#e63946" stroke="{DK}" stroke-width="3"/><path d="M-22,-154 q3,-6 8,-6" stroke="#fff" stroke-width="3" stroke-linecap="round" fill="none" opacity=".8"/>')
    elif kind=='cap':
        a=(f'<path d="M12,-90 C10,-112 46,-114 50,-90Z" fill="#43a047" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/><path d="M46,-91 q18,-2 22,4 q-14,3 -24,0z" fill="#43a047" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/>'
           f'<path d="M-22,-14 L-34,-40" stroke="{DK}" stroke-width="0"/>')
    elif kind=='scarf':
        a=(f'<path d="M12,-54 C22,-44 38,-46 46,-56 L48,-46 C38,-34 20,-34 10,-44Z" fill="#e63946" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/><path d="M14,-42 l-3,16 l12,0 l-2,-14z" fill="#e63946" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/>')
    elif kind=='bow':
        a=(f'<path d="M30,-95 l-12,-10 v20z M30,-95 l12,-10 v20z" fill="#8e44ad" stroke="{DK}" stroke-width="2.6" stroke-linejoin="round" transform="translate(-2,-2)"/>')
    elif kind=='hat':
        a=(f'<ellipse cx="28" cy="-92" rx="28" ry="6" fill="#f4e3b0" stroke="{DK}" stroke-width="3"/><path d="M12,-94 C12,-112 44,-112 44,-94Z" fill="#f4e3b0" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/><circle cx="38" cy="-100" r="5" fill="#e63946" stroke="{DK}" stroke-width="2"/><circle cx="38" cy="-100" r="1.8" fill="#ffd54a"/>')
    elif kind=='herr':
        a=(f'<path d="M12,-92 C10,-114 46,-114 46,-92Z" fill="#6b4a2b" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/><path d="M8,-92 h46" stroke="{DK}" stroke-width="5" stroke-linecap="round"/><path d="M8,-92 h46" stroke="#6b4a2b" stroke-width="2" stroke-linecap="round"/>'
           f'<path d="M30,-50 l-9,-6 v12z M30,-50 l9,-6 v12z" fill="#2a6f4e" stroke="{DK}" stroke-width="2" stroke-linejoin="round"/>'
           f'<path d="M26,-96 q4,-8 12,-6" stroke="none" fill="none"/>'
           f'<path d="M24,-84 q6,-6 12,-1 M40,-84 q5,-4 9,0" stroke="#ddd" stroke-width="3.5" stroke-linecap="round" fill="none"/>')
    elif kind=='dame':
        a=(f'<path d="M10,-92 C8,-110 48,-112 48,-92Z" fill="#7e57c2" stroke="{DK}" stroke-width="3" stroke-linejoin="round"/><path d="M4,-91 q26,8 52,0" stroke="{DK}" stroke-width="3" stroke-linecap="round" fill="#7e57c2"/>'
           f'<path d="M-30,-6 L-30,-14" stroke="none"/><rect x="42" y="-30" width="22" height="16" rx="3" fill="#8d5524" stroke="{DK}" stroke-width="2.6"/><path d="M44,-30 q9,-12 18,0" fill="none" stroke="{DK}" stroke-width="2.6"/>'
           f'<path d="M12,-50 q10,6 22,0" stroke="#fff" stroke-width="3" stroke-dasharray="1 4.5" stroke-linecap="round" fill="none"/>')
    elif kind=='plain':
        a=''
    return f'<g transform="translate({x:.1f},{y:.1f}) rotate({tilt}) scale({s:.3f})">{o}{a}</g>'
def doc(ducks,vb,title):
    ducks=sorted(ducks,key=lambda d:d[1])
    body=''.join(duck(*d) for d in ducks)
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" role="img" aria-label="{title}"><title>{title}</title>{body}</svg>'
T='Entenmarsch: die IT-Ente mit Brille und Krawatte führt Opa, Oma, Eltern, Kinder und Freunde an'
def snake(p0,p1,n,amp,waves,s0,s1,kinds,ph=0):
    out=[]
    dx,dy=p1[0]-p0[0],p1[1]-p0[1]; L=math.hypot(dx,dy); nx,ny=-dy/L,dx/L
    for i in range(n):
        t=i/(n-1)
        off=amp*math.sin(t*2*math.pi*waves+ph)*(0.4+0.6*t)
        out.append((p0[0]+dx*t+nx*off,p0[1]+dy*t+ny*off,s0+(s1-s0)*t**1.1,kinds[i]))
    return out

def row():
    kinds=['it','opa','oma','mama','kind','cap','hat','scarf','herr','dame','bow']
    P=[(310,305),(-120,310),(520,190),(30,70)]
    def bz(u):
        v=1-u; return tuple(v**3*P[0][i]+3*v*v*u*P[1][i]+3*v*u*u*P[2][i]+u**3*P[3][i] for i in (0,1))
    pts=[bz(i/2000) for i in range(2001)]
    cum=[0]
    for i in range(1,2001): cum.append(cum[-1]+math.hypot(pts[i][0]-pts[i-1][0],pts[i][1]-pts[i-1][1]))
    tot=cum[-1]
    out=[]; d=0.0
    for k in kinds:
        j=min(range(2001),key=lambda i:abs(cum[i]-d)) if d<tot else 2000
        x,y=pts[j]; q=d/tot
        s=0.8*math.exp(-1.5*q)
        op=1
        out.append((x,y,s,k,op))
        d+=(100 if k=='it' else 92)*s+4
    return out
def mk(op_kinds,vb='86 58 292 266'):
    out=[]
    for x,y,s,k,op in op_kinds:
        g=duck(x,y,s,k)
        out.append((y,f'<g opacity="{op:.2f}">{g}</g>'))
    out.sort()
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" role="img" aria-label="{T}"><title>{T}</title>'+''.join(g for _,g in out)+'</svg>'
open('/tmp/w/g2/marsch.svg','w').write(mk(row()))

import re
cloud=open('/tmp/w/cloud.svg').read()
inner=cloud[cloud.index('>',cloud.index('<svg'))+1:cloud.rindex('</svg>')]
inner=re.sub(r'<title>.*?</title>','',inner,flags=re.S)
k=1.3
ducks=sorted(row(),key=lambda d:d[1])
dg=''.join(duck(x,y,s,kk,step=(kk=='it')) for x,y,s,kk,op in ducks)
LX,LY=100,478
tx,ty=LX-310*k,LY-305*k
T2='Entenmarsch zur sicheren Cloud: Die IT-Ente mit Brille und Krawatte steht schon mit einem Fuß in der Cloud, dahinter stehen Opa, Oma, Familie und Freunde Schlange'
svg=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-198 78 990 420" role="img" aria-label="{T2}"><title>{T2}</title>{inner}<g transform="translate({tx:.1f},{ty:.1f}) scale({k})">{dg}</g></svg>'
open('/tmp/w/g2/marsch-cloud.svg','w').write(svg)
open('/tmp/w/g2/marsch.svg','w').write(mk(row()))
