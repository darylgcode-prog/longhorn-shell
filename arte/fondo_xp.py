# Fondo del diseño «Colina»: loma verde, cordillera, araucarias y volantín. Dibujo propio.
import cairocffi as C, math, random
W,H=2560,1440; s=C.ImageSurface(C.FORMAT_ARGB32,W,H); x=C.Context(s); random.seed(5)
def h(c,a=1): return (int(c[1:3],16)/255,int(c[3:5],16)/255,int(c[5:7],16)/255,a)
def lg(y0,y1,st):
    g=C.LinearGradient(0,y0,0,y1)
    for p,c in st: g.add_color_stop_rgba(p,*c)
    return g
x.set_source(lg(0,1000,[(0,h('#1c5fcf')),(.45,h('#4c97ee')),(.8,h('#a5d3fb')),(1,h('#e6f5ff'))])); x.paint()
def nube(cx,cy,w,al,op,sem):
    R=random.Random(sem)
    for i in range(int(w/9)):
        t=R.gauss(0,.27); px=cx+t*w; e=math.exp(-(t*2.3)**2); r=R.uniform(.35,1)*al*(.25+e*.8); py=cy-abs(R.gauss(0,.34))*al*e*1.5
        g=C.RadialGradient(px,py-r*.25,r*.1,px,py,r); g.add_color_stop_rgba(0,1,1,1,.34*op); g.add_color_stop_rgba(.6,.96,.98,1,.16*op); g.add_color_stop_rgba(1,.9,.95,1,0); x.set_source(g); x.arc(px,py,r,0,7); x.fill()
for a in ((430,300,900,120,1,1),(1500,190,1100,95,.9,2),(2250,430,760,130,1,3),(1050,520,900,80,.8,4),(1900,650,1200,70,.7,6),(250,640,700,75,.7,7)): nube(*a)
# cordillera
def cad(y0,am,sem,c1,c2,nieve):
    R=random.Random(sem); p=[(0,0.)]
    def frac(a,b,ya,yb,d,o):
        if b-a<6: return
        m=(a+b)/2; ym=(ya+yb)/2+R.uniform(-1,1)*d; frac(a,m,ya,ym,d*.53,o); o.append((m,ym)); frac(m,b,ym,yb,d*.53,o)
    o=[(-10,0)]; n=9
    ks=[(-10+i*(W+20)/n,R.uniform(.35,1)*am if i%2 else R.uniform(0,.35)*am) for i in range(n+1)]
    for (a,ya),(b,yb) in zip(ks,ks[1:]): frac(a,b,ya,yb,am*.2,o); o.append((b,yb))
    x.move_to(-10,H)
    for a,v in o: x.line_to(a,y0-v)
    x.line_to(W+10,H); x.close_path(); x.set_source(lg(y0-am,y0+60,[(0,h(c1)),(1,h(c2))])); x.fill()
    if nieve:
        for (a,v),(b,w) in zip(o,o[1:]):
            m=max(v,w)
            if m>am*.42:
                k=(m-am*.42)*R.uniform(.45,.95); x.move_to(a,y0-v); x.line_to(b,y0-w); x.line_to(b,y0-w+k); x.line_to(a,y0-v+k*R.uniform(.6,1)); x.close_path(); x.set_source_rgba(1,1,1,.92 if w<v else .72); x.fill()
cad(960,290,3,'#7ea6d8','#c2dcf2',True); cad(985,120,8,'#5f93b8','#9cc7c4',False)
def loma(f,c,hierba):
    x.move_to(0,H)
    for i in range(0,W+8,8): x.line_to(i,f(i))
    x.line_to(W,H); x.close_path(); x.set_source(c); x.fill()
    if hierba:
        for _ in range(hierba):
            i=random.random()*W; y0=f(i); y=y0+random.random()**1.3*(H-y0); l=5+(y-y0)/(H-y0+1)*20; q=random.uniform(-.35,.55); c=random.choice(['#b9ee5c','#4aa52c','#2f8a2a','#8fd63f','#d6f57e'])
            x.set_source_rgba(*h(c,random.uniform(.15,.5))); x.set_line_width(1+l*.05); x.move_to(i,y); x.curve_to(i,y-l*.5,i+q*l*.5,y-l*.9,i+q*l,y-l); x.stroke()
f1=lambda i:1010+46*math.sin(i/520+1.2)
f2=lambda i:1075-150*math.exp(-((i-1720)/760)**2)+70*math.exp(-((i-300)/520)**2)
f3=lambda i:1270-120*math.exp(-((i-520)/800)**2)+30*math.sin(i/410)
loma(f1,lg(960,1150,[(0,h('#5fae5a')),(1,h('#3c8f45'))]),0)
loma(f2,lg(920,1440,[(0,h('#a4e04c')),(.4,h('#6cc238')),(1,h('#2f8f2f'))]),16000)
# sombras de nubes sobre la loma
for cx,cy,rx in ((1250,1090,330),(2200,1060,260)):
    x.save(); x.translate(cx,cy); x.scale(1,.22); g=C.RadialGradient(0,0,0,0,0,rx); g.add_color_stop_rgba(0,.05,.3,.1,.32); g.add_color_stop_rgba(1,.05,.3,.1,0); x.set_source(g); x.arc(0,0,rx,0,7); x.fill(); x.restore()
def arauc(px,a):
    y=f2(px)+6; x.set_line_cap(1)
    x.set_source_rgba(*h('#4a3524')); x.set_line_width(a*.045); x.move_to(px,y); x.line_to(px,y-a*.86); x.stroke()
    for k in range(9):
        t=k/8; yy=y-a*(.48+.42*t); l=a*.36*(1-t*.62); 
        for sg in (-1,1):
            for c,d,g in (('#1f5a30',2,.05),('#3c8a42',-2,.032)):
                x.set_source_rgba(*h(c)); x.set_line_width(a*g); x.move_to(px,yy+d); x.curve_to(px+sg*l*.5,yy+a*.035+d,px+sg*l*.8,yy+d,px+sg*l,yy-a*.055+d); x.stroke()
    x.set_source_rgba(*h('#2f7a3a')); x.arc(px,y-a*.93,a*.06,0,7); x.fill()
arauc(1930,250); arauc(2060,180); arauc(1845,150)
loma(f3,lg(1140,1440,[(0,h('#8bd43e')),(1,h('#1f7a2a'))]),14000)
for _ in range(420):
    i=random.random()*W; y0=f3(i); y=y0+random.random()*(H-y0); r=2.2+(y-y0)/200*4; c=random.choice(['#fff6d0','#ffd23f','#ff9a3c','#ffffff'])
    for k in range(5): x.set_source_rgba(*h(c,.95)); x.arc(i+math.cos(k*1.257)*r,y+math.sin(k*1.257)*r*.7,r*.62,0,7); x.fill()
    x.set_source_rgba(*h('#e8a020')); x.arc(i,y,r*.45,0,7); x.fill()
# volantín
vx,vy=760,330; x.set_source_rgba(1,1,1,.7); x.set_line_width(2); x.move_to(vx,vy); x.curve_to(900,600,1200,760,1600,f2(1600)); x.stroke()
x.save(); x.translate(vx,vy); x.rotate(-.35)
for p,c in (((0,-78,62,0,0,0),'#ffd23f'),((62,0,0,78,0,0),'#e8483f'),((0,78,-62,0,0,0),'#2f8fe8'),((-62,0,0,-78,0,0),'#4cb84a')): x.move_to(p[0],p[1]); x.line_to(p[2],p[3]); x.line_to(p[4],p[5]); x.close_path(); x.set_source_rgba(*h(c)); x.fill()
x.set_source_rgba(1,1,1,.8); x.set_line_width(3); x.move_to(0,-78); x.line_to(0,78); x.move_to(-62,0); x.curve_to(-20,-14,20,-14,62,0); x.stroke()
x.set_source_rgba(*h('#e8483f')); x.set_line_width(5); x.move_to(0,78); x.curve_to(20,120,-25,150,0,200); x.stroke(); x.restore()
s.write_to_png('/tmp/fondo_xp.png')
