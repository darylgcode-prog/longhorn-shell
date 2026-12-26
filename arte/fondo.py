import cairocffi as C, math, random, io, cairosvg
from tsuno import tsuno
W,H=2560,1440; s=C.ImageSurface(C.FORMAT_ARGB32,W,H); x=C.Context(s); random.seed(11)
def lg(y0,y1,st):
    g=C.LinearGradient(0,y0,0,y1)
    for p,c in st: g.add_color_stop_rgba(p,*c)
    return g
def h(c,a=1): return (int(c[1:3],16)/255,int(c[3:5],16)/255,int(c[5:7],16)/255,a)
x.set_source(lg(0,1050,[(0,h('#1f2a6b')),(.3,h('#4a55b8')),(.55,h('#a679d0')),(.78,h('#ff9fb8')),(1,h('#ffd9a8'))])); x.paint()
for i in range(260):
    y=random.random()**1.6*560; r=random.uniform(.8,2.6); x.set_source_rgba(1,1,1,(1-y/600)*random.uniform(.3,1)); x.arc(random.random()*W,y,r,0,7); x.fill()
for cx,cy in ((380,190),(1180,120),(2050,300),(820,330)):
    x.set_source_rgba(1,1,1,.9)
    x.move_to(cx,cy-16)
    for a in range(1,9): r=16 if a%2==0 else 3; x.line_to(cx+math.sin(a*math.pi/4)*r,cy-math.cos(a*math.pi/4)*r)
    x.fill()
# sol
g=C.RadialGradient(1640,820,40,1640,820,620); g.add_color_stop_rgba(0,1,.97,.8,.95); g.add_color_stop_rgba(.2,1,.85,.65,.55); g.add_color_stop_rgba(1,1,.7,.7,0); x.set_source(g); x.paint()
x.set_source_rgba(1,.98,.88,1); x.arc(1640,820,92,0,7); x.fill()
# estela
x.set_line_cap(1)
for i in range(60):
    t=i/60; x.set_source_rgba(1,1,1,t*.75); x.set_line_width(1+t*5); x.move_to(300+t*760,560-t*300); x.line_to(300+(t+1/60)*760,560-(t+1/60)*300); x.stroke()
# nubes con sombra plana
def nube(cx,by,w,hh,cols,sem):
    R=random.Random(sem); cs=[]
    n=int(w/46)
    for i in range(n):
        t=i/(n-1); e=math.sin(t*math.pi)**.8
        for k in range(3): 
            r=R.uniform(.45,1)*hh*.36*(.35+e); cs.append((cx-w/2+t*w+R.uniform(-30,30),by-R.random()*e*hh*.75,r))
    x.save(); x.rectangle(0,0,W,by); x.clip()
    for dx,dy,k,c in ((0,0,1,cols[0]),(-7,-10,.93,cols[1]),(-16,-24,.78,cols[2])):
        x.set_source(lg(by-hh*1.1,by,[(0,h(c)),(1,h(cols[3]))]) if dx==0 else lg(by-hh*1.1,by,[(0,h(c)),(.65,h(c)),(1,h(cols[3],0))]))
        for a,b,r in cs: x.arc(a+dx,b+dy,r*k,0,7); x.fill()
    x.restore()
nube(420,900,1250,420,('#b27fc9','#e9a3cf','#ffe3ea','#ffb9bf'),1)
nube(2230,900,1100,520,('#b886cc','#f0a9cc','#fff0ea','#ffc3b5'),5)
nube(1250,930,900,200,('#d795c6','#ffbccb','#fff1e6','#ffd0b0'),9)
# mar y reflejo
x.rectangle(0,900,W,H-900); x.set_source(lg(900,1300,[(0,h('#ffc2a8')),(.25,h('#e58fb5')),(.7,h('#6a5cb5')),(1,h('#33357f'))])); x.fill()
for i in range(420):
    y=903+random.random()**1.7*330; sp=30+(y-900)*1.1; c=1640+random.gauss(0,sp); l=random.uniform(12,70)*(1+(y-900)/200)
    x.set_source_rgba(1,.96,.82,random.uniform(.25,.85)); x.set_line_width(1.5+(y-900)/110); x.move_to(c-l/2,y); x.line_to(c+l/2,y); x.stroke()
for i in range(230):
    y=915+random.random()*300; c=random.random()*W; l=random.uniform(20,110); x.set_source_rgba(1,.85,.92,.2); x.set_line_width(2); x.move_to(c,y); x.line_to(c+l,y); x.stroke()
def monte(y0,am,c1,c2,f,fa,xmin=0,xmax=W,ey=1):
    x.move_to(xmin,H)
    for i in range(xmin,xmax+10,10): 
        t=(i-xmin)/(xmax-xmin); x.line_to(i,y0-am*(math.sin(i/f+fa)*.5+math.sin(i/f*2.3+fa*2)*.25+.4)*(math.sin(math.pi*t)**ey if ey else 1))
    x.line_to(xmax,H); x.close_path(); x.set_source(lg(y0-am,y0+160,[(0,h(c1)),(1,h(c2))])); x.fill()
x.save(); x.rectangle(0,0,W,903); x.clip(); monte(905,150,'#8d6fc0','#c98fc4',210,1,-200,1250,.7); monte(905,110,'#7a62b8','#b483c2',160,3,1900,2800,.7); x.restore()
# colina
def cy(i): return 1190+90*math.sin(i/620+2.4)-60*math.exp(-((i-640)/420)**2)
x.move_to(0,H)
for i in range(0,W+10,10): x.line_to(i,cy(i))
x.line_to(W,H); x.close_path(); x.set_source(lg(1080,H,[(0,h('#5fb58a')),(.35,h('#2f8079')),(1,h('#1c3d63'))])); x.fill()
for i in range(2600):
    a=random.random()*W; b=cy(a)+random.random()**1.5*240; l=random.uniform(9,26); t=(b-cy(a))/240
    c=h(random.choice(['#8fdca0','#6fcf97','#c6ee9f','#ffd9a8']),(1-t)*.75); x.set_source_rgba(*c); x.set_line_width(2.6); x.move_to(a,b); x.curve_to(a+2,b-l*.5,a+6,b-l*.8,a+random.uniform(6,14),b-l); x.stroke()
def flor(cx,cyy,r,a,al=1):
    x.save(); x.translate(cx,cyy); x.rotate(a)
    for k in range(5):
        x.save(); x.rotate(k*2*math.pi/5); x.move_to(0,0); x.curve_to(-r*.75,-r*.5,-r*.5,-r*1.05,-r*.12,-r*.98); x.line_to(0,-r*.82); x.line_to(r*.12,-r*.98); x.curve_to(r*.5,-r*1.05,r*.75,-r*.5,0,0)
        g=C.RadialGradient(0,0,0,0,0,r); g.add_color_stop_rgba(0,*h('#ff7fae',al)); g.add_color_stop_rgba(.5,*h('#ffc3da',al)); g.add_color_stop_rgba(1,*h('#fff0f6',al)); x.set_source(g); x.fill(); x.restore()
    x.set_source_rgba(*h('#ffd76a',al)); x.arc(0,0,r*.14,0,7); x.fill(); x.restore()
# árbol de cerezo a la izquierda, ramas en arco
x.set_line_join(1); hojas=[]
def rama(px,py,a,l,g,n):
    qx,qy=px+math.cos(a)*l,py+math.sin(a)*l
    x.set_source_rgba(*h('#3b2550')); x.set_line_width(g); x.move_to(px,py); x.curve_to(px+math.cos(a-.25)*l*.4,py+math.sin(a-.25)*l*.4,px+math.cos(a+.1)*l*.7,py+math.sin(a+.1)*l*.7,qx,qy); x.stroke()
    if n<=3: hojas.extend((qx+random.gauss(0,46),qy+random.gauss(0,36)) for _ in range(9))
    if n==0: return
    for d in ((-.42,.3) if n%2 else (-.3,.45)): rama(qx,qy,a+d+random.uniform(-.14,.14),l*random.uniform(.72,.86),g*.66,n-1)
x.move_to(-60,H); x.curve_to(40,1150,30,1000,70,760); x.line_to(150,760); x.curve_to(150,1000,190,1180,290,H); x.close_path(); x.set_source(lg(760,H,[(0,h('#4a2f62')),(1,h('#2a1c44'))])); x.fill()
rama(110,790,-1.15,240,64,6); rama(105,850,-.55,210,40,5); rama(90,800,-1.9,200,46,5)
for a,b in hojas:
    x.set_source_rgba(*h(random.choice(['#e57fb0','#f29ac2','#d86fa8']),.55)); x.arc(a,b+10,random.uniform(26,50),0,7); x.fill()
for a,b in hojas:
    x.set_source_rgba(*h(random.choice(['#ffb7d5','#ffc9df','#ffd8e8']),.75)); x.arc(a-8,b-8,random.uniform(16,34),0,7); x.fill()
for a,b in random.sample(hojas,min(300,len(hojas))): flor(a+random.gauss(0,16),b+random.gauss(0,16),random.uniform(11,20),random.random()*6)
for i in range(110):
    a,b=random.random()*W,random.random()*H; r=random.uniform(6,15); x.save(); x.translate(a,b); x.rotate(random.random()*6); x.scale(1,.55); x.move_to(0,-r); x.curve_to(r,-r,r,r*.6,0,r); x.curve_to(-r,r*.6,-r,-r,0,-r); x.set_source_rgba(*h(random.choice(['#ffc3da','#ffe3ee','#ff9fc4']),random.uniform(.6,.95))); x.fill(); x.restore()
# Tsuno mirando el atardecer
png=C.ImageSurface.create_from_png(io.BytesIO(cairosvg.svg2png(tsuno('feliz').encode(),output_width=230)))
bx=930; by=cy(bx+115)+14
x.save(); x.translate(bx+115,by-4); x.scale(1,.2); x.set_source_rgba(.05,.1,.25,.4); x.arc(0,0,62,0,7); x.fill(); x.restore()
x.set_source_surface(png,bx,by-png.get_height()+4); x.paint()
s.write_to_png('fondo.png')
