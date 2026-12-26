import cairosvg
OUT='#3a2a55'
def ojo(cx,modo):
    if modo=='cerrado': return f'<path d="M{cx-19},158 Q{cx},172 {cx+19},158" fill="none" stroke="{OUT}" stroke-width="5" stroke-linecap="round"/><path d="M{cx-17},162 l-5,5 M{cx+17},162 l5,5" stroke="{OUT}" stroke-width="3" stroke-linecap="round"/>'
    if modo=='feliz': return f'<path d="M{cx-18},164 Q{cx},140 {cx+18},164" fill="none" stroke="{OUT}" stroke-width="5.5" stroke-linecap="round"/>'
    if modo=='apuro': return f'<path d="M{cx-14},146 L{cx+12},157 L{cx-14},168" fill="none" stroke="{OUT}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" transform="{"" if cx<150 else f"translate({2*cx},0) scale(-1,1)"}"/>'
    s=-1 if cx<150 else 1
    return f'''<ellipse cx="{cx}" cy="157" rx="18" ry="23" fill="#fff"/>
    <ellipse cx="{cx-s}" cy="158" rx="15.5" ry="21" fill="url(#iris)"/><ellipse cx="{cx-s}" cy="155" rx="7" ry="10" fill="#4a1f2e"/>
    <path d="M{cx-14-s},167 Q{cx-s},183 {cx+14-s},167 Q{cx-s},175 {cx-14-s},167" fill="#ffe9a0" opacity=".9"/>
    <ellipse cx="{cx-6}" cy="148" rx="5.5" ry="7" fill="#fff"/><circle cx="{cx+6}" cy="168" r="3" fill="#fff"/>
    <path d="M{cx-21},150 Q{cx-12},131 {cx+4},132 Q{cx+17},133 {cx+21},150 Q{cx+10},139 {cx},139 Q{cx-10},139 {cx-21},150Z" fill="{OUT}"/>
    <path d="M{cx+s*18},146 l{s*8},-5 M{cx+s*20},151 l{s*7},-1" stroke="{OUT}" stroke-width="3" stroke-linecap="round"/>'''
def cuerno():
    return f'''<path d="M96,66 C70,66 44,56 34,22 C33,14 41,12 45,19 C58,40 80,42 112,46 Z" fill="url(#cuerno)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/>
    <path d="M78,45 q-3,9 -6,16 M62,37 q-5,7 -8,13 M50,26 q-5,4 -8,8" stroke="#c99a62" stroke-width="3" fill="none" stroke-linecap="round"/>'''
def tsuno(pose):
    e={'normal':'abierto','parpadeo':'cerrado','feliz':'feliz','sueno':'cerrado','apuro':'apuro'}[pose]
    boca={'normal':f'<path d="M140,187 Q145,193 150,188 Q155,193 160,187" fill="none" stroke="{OUT}" stroke-width="3.5" stroke-linecap="round"/>',
     'feliz':f'<path d="M136,183 Q150,188 164,183 Q162,205 150,205 Q138,205 136,183Z" fill="#c2405e" stroke="{OUT}" stroke-width="3.5" stroke-linejoin="round"/><path d="M142,199 Q150,191 158,199 Q150,207 142,199Z" fill="#ff8fa3"/>',
     'sueno':f'<ellipse cx="150" cy="191" rx="5" ry="6" fill="#c2405e" stroke="{OUT}" stroke-width="3"/>',
     'apuro':f'<path d="M134,194 q5,-8 10,0 t10,0 t10,0" fill="none" stroke="{OUT}" stroke-width="3.5" stroke-linecap="round"/>'}
    boca['parpadeo']=boca['normal']
    brazos={'feliz':f'''<path d="M108,246 C84,238 74,220 70,208 L88,200 C94,214 104,222 122,228Z" fill="url(#ropa)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><circle cx="78" cy="201" r="10" fill="#ffe3d3" stroke="{OUT}" stroke-width="4"/>
       <path d="M192,246 C216,238 226,220 230,208 L212,200 C206,214 196,222 178,228Z" fill="url(#ropa)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><circle cx="222" cy="201" r="10" fill="#ffe3d3" stroke="{OUT}" stroke-width="4"/>'''}.get(pose,
       f'''<path d="M112,234 C94,248 92,268 98,284 L116,282 C114,268 118,256 126,246Z" fill="url(#ropa)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><circle cx="107" cy="287" r="9" fill="#ffe3d3" stroke="{OUT}" stroke-width="4"/>
       <path d="M188,234 C206,248 208,268 202,284 L184,282 C186,268 182,256 174,246Z" fill="url(#ropa)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><circle cx="193" cy="287" r="9" fill="#ffe3d3" stroke="{OUT}" stroke-width="4"/>''')
    extra={'sueno':'<path d="M236,88 h20 l-20,24 h20 M260,62 h15 l-15,18 h15 M280,42 h10 l-10,12 h10" fill="none" stroke="#4a3a80" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/><path d="M236,88 h20 l-20,24 h20 M260,62 h15 l-15,18 h15 M280,42 h10 l-10,12 h10" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>',
     'apuro':f'<path d="M236,98 C228,112 224,120 230,127 C237,133 246,128 245,119 C244,111 240,106 236,98Z" fill="#9fe0ff" stroke="{OUT}" stroke-width="3.5"/>',
     'feliz':'<g fill="#ffd76a" stroke="#fff" stroke-width="2"><path d="M32,120 l4,10 10,4 -10,4 -4,10 -4,-10 -10,-4 10,-4z"/><path d="M268,104 l5,12 12,5 -12,5 -5,12 -5,-12 -12,-5 12,-5z"/></g>'}.get(pose,'')
    return f'''<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 300 340">
<defs><linearGradient id="pelo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8a7be0"/><stop offset=".55" stop-color="#6a86ea"/><stop offset="1" stop-color="#ff9ec7"/></linearGradient>
<linearGradient id="atras" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5a4bb0"/><stop offset=".6" stop-color="#5468c8"/><stop offset="1" stop-color="#e67fb2"/></linearGradient>
<linearGradient id="cuerno" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#f1cf9a"/><stop offset="1" stop-color="#fffaf0"/></linearGradient>
<linearGradient id="iris" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9c3b2c"/><stop offset=".55" stop-color="#ff9a3c"/><stop offset="1" stop-color="#ffd76a"/></linearGradient>
<linearGradient id="ropa" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#cfe3fb"/></linearGradient>
<linearGradient id="falda" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3f6fb8"/><stop offset="1" stop-color="#2a4688"/></linearGradient>
<radialGradient id="piel" cx=".5" cy=".45" r=".6"><stop offset="0" stop-color="#fff1e8"/><stop offset="1" stop-color="#ffdcca"/></radialGradient></defs>
<path d="M150,40 C78,40 52,92 56,150 C58,186 46,204 40,216 C58,222 74,216 82,208 L88,226 L212,226 L218,208 C226,216 242,222 260,216 C254,204 242,186 244,150 C248,92 222,40 150,40Z" fill="url(#atras)" stroke="{OUT}" stroke-width="4.5" stroke-linejoin="round"/>
<path d="M132,296 l-2,24 q-1,10 -14,10 h20 q8,0 8,-8 l1,-26z M168,296 l2,24 q1,10 14,10 h-20 q-8,0 -8,-8 l-1,-26z" fill="#ffe3d3" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/>
<path d="M115,320 q0,12 5,12 h22 q5,0 4,-12 z M185,320 q0,12 -5,12 h-22 q-5,0 -4,-12z" fill="#35518f" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/>
<path d="M118,266 L98,302 Q150,316 202,302 L182,266Z" fill="url(#falda)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><path d="M126,276 l-8,28 M150,276 v32 M174,276 l8,28" stroke="#22386e" stroke-width="3"/><path d="M103,293 Q150,307 197,293" stroke="#ffb7d5" stroke-width="4" fill="none"/>
<path d="M118,224 Q150,214 182,224 L188,272 Q150,284 112,272Z" fill="url(#ropa)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/>
{brazos}
<path d="M116,222 L150,250 L184,222 L178,214 H122Z" fill="#3f6fb8" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><path d="M124,225 L150,245 L176,225" stroke="#fff" stroke-width="2.5" fill="none"/>
<path d="M150,248 L130,240 Q126,252 132,262Z M150,248 L170,240 Q174,252 168,262Z" fill="#ff8fbe" stroke="{OUT}" stroke-width="3.5" stroke-linejoin="round"/><circle cx="150" cy="249" r="6" fill="#ffd76a" stroke="{OUT}" stroke-width="3"/>
<path d="M150,66 C98,66 76,104 78,146 C80,190 112,216 150,216 C188,216 220,190 222,146 C224,104 202,66 150,66Z" fill="url(#piel)" stroke="{OUT}" stroke-width="4"/>
<path d="M80,140 Q90,122 96,112 Q104,134 122,118 Q132,130 150,112 Q170,132 182,116 Q196,132 206,112 Q212,124 221,140 L221,122 Q190,84 150,88 Q100,86 80,122Z" fill="#eab49f" opacity=".55"/>
<ellipse cx="98" cy="184" rx="14" ry="8" fill="#ff8fa3" opacity=".55"/><ellipse cx="202" cy="184" rx="14" ry="8" fill="#ff8fa3" opacity=".55"/>
{ojo(113,e)}{ojo(187,e)}{boca[pose]}
<g>{cuerno()}</g><g transform="translate(300,0) scale(-1,1)">{cuerno()}</g>
<path d="M150,36 C86,34 62,82 64,132 C64,162 60,176 54,190 C72,188 82,172 84,150 C92,140 98,124 102,106 C104,122 110,128 118,132 C128,122 136,110 140,94 C144,114 152,126 166,134 C172,124 176,114 178,102 C186,122 200,136 216,150 C218,172 228,188 246,190 C240,176 236,162 236,132 C238,82 214,34 150,36Z" fill="url(#pelo)" stroke="{OUT}" stroke-width="4.5" stroke-linejoin="round"/>
<path d="M88,92 Q104,62 140,58 Q112,72 98,100Z M168,58 Q198,64 212,94 Q196,74 168,58Z" fill="#fff" opacity=".45"/>
<path d="M150,38 Q146,60 141,92 M150,38 Q168,64 178,100 M146,40 Q114,62 103,104" stroke="#5a4bb0" stroke-width="2.5" fill="none" opacity=".6"/>
<path d="M146,38 C136,16 152,4 170,10 C158,14 156,24 160,38Z" fill="url(#pelo)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/>
<g transform="translate(208,92) rotate(14)"><path d="M0,-15 C6,-22 15,-14 9,-5 C20,-6 21,7 10,7 C13,18 1,20 0,10 C-1,20 -13,18 -10,7 C-21,7 -20,-6 -9,-5 C-15,-14 -6,-22 0,-15Z" fill="#ffb7d5" stroke="{OUT}" stroke-width="3" stroke-linejoin="round"/><circle r="4.5" fill="#ffd76a"/></g>
{extra}</svg>'''
def extra(nombre):
    """Poses para pasear: parten de las normales y cambian piernas, falda y hacia dónde mira."""
    import re
    base={'paso1':'normal','paso2':'normal','sentada1':'normal','sentada2':'normal','sentada_ojos':'parpadeo','dormida':'sueno'}[nombre]
    t=tsuno(base)
    i=t.index('<path d="M132,296'); j=t.index('<path d="M118,266'); k=t.index('<path d="M118,224')
    piel=f'fill="#ffe3d3" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"'; zap=f'fill="#35518f" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"'
    def pierna(x,y,giro): # una pierna con zapato, colgando desde la cadera
        return f'<g transform="translate({x},{y}) rotate({giro})"><path d="M-9,-6 L-7,26 H8 L9,-6Z" {piel}/><path d="M-11,22 q-1,14 5,14 h14 q8,0 5,-14z" {zap}/></g>'
    if nombre.startswith('paso'):
        a,b=((-6,14) if nombre=='paso1' else (14,-6))
        piernas=pierna(133,296-(10 if nombre=='paso1' else 0),a)+pierna(167,296-(0 if nombre=='paso1' else 10),-b)
        t=t[:i]+piernas+t[j:]
        # mira hacia donde camina
        m=re.search(r'<ellipse cx="98" cy="184"',t).start(); n=t.index('<g><path d="M96,66')
        t=t[:m]+'<g transform="translate(9,0)">'+t[m:n]+'</g>'+t[n:]
    else:
        g=(8,-8) if nombre!='sentada2' else (-4,4)
        falda=f'<path d="M116,266 L92,296 Q90,308 104,310 H196 Q210,308 208,296 L184,266Z" fill="url(#falda)" stroke="{OUT}" stroke-width="4" stroke-linejoin="round"/><path d="M128,276 l-12,30 M150,276 v32 M172,276 l12,30" stroke="#22386e" stroke-width="3"/><path d="M95,300 Q150,309 205,300" stroke="#ffb7d5" stroke-width="4" fill="none"/>'
        # las piernas van delante del borde donde se sienta
        t=t[:i]+falda+t[k:]
        t=t.replace('</svg>','')+pierna(130,312,g[0])+pierna(170,312,g[1])+'</svg>'
        t=t.replace('viewBox="0 0 300 340"','viewBox="0 0 300 360"')
        if nombre=='dormida': t=t.replace('</defs>','</defs>',1)
    return t
def gesto(nombre):
    """Gestos con objetos: parten de una pose y cambian brazos, cara y lo que lleva en las manos."""
    b=f'stroke="{OUT}" stroke-width="4" stroke-linejoin="round" stroke-linecap="round"'
    mano=lambda x,y: f'<circle cx="{x}" cy="{y}" r="10" fill="#ffe3d3" {b}/>'
    # los dos brazos doblados hacia el pecho, sujetando algo
    junto=f'<path d="M110,236 C92,250 96,272 118,276 L132,266 C122,262 118,254 126,246Z M190,236 C208,250 204,272 182,276 L168,266 C178,262 182,254 174,246Z" fill="url(#ropa)" {b}/>'
    ab=lambda lado: f'<path d="M112,234 C94,248 92,268 98,284 L116,282 C114,268 118,256 126,246Z" fill="url(#ropa)" {b}/>'+mano(107,287) if lado<0 else f'<path d="M188,234 C206,248 208,268 202,284 L184,282 C186,268 182,256 174,246Z" fill="url(#ropa)" {b}/>'+mano(193,287)
    sube=f'<path d="M192,246 C216,238 232,214 236,192 L218,186 C212,204 198,218 178,228Z" fill="url(#ropa)" {b}/>'+mano(228,184)
    corazon=lambda x,y,k: f'<path transform="translate({x},{y}) scale({k})" d="M0,6 C-14,-6 -8,-16 0,-8 C8,-16 14,-6 0,6Z" fill="#ff7fae" stroke="#fff" stroke-width="2.5"/>'
    base,brazo,encima,boca={
     'lee':('normal',junto+mano(118,272)+mano(182,272),f'<path d="M150,262 L108,252 V288 L150,298 L192,288 V252Z" fill="#c2405e" {b}/><path d="M150,258 L113,249 V283 L150,293 L187,283 V249Z" fill="#fff8ea" stroke="{OUT}" stroke-width="3" stroke-linejoin="round"/><path d="M150,258 V293 M121,259 l21,5 M121,267 l21,5 M179,259 l-21,5 M179,267 l-21,5" stroke="#b9a68a" stroke-width="2.5"/>',None),
     'come':('feliz',junto+mano(128,262)+mano(172,262),f'<path d="M112,246 Q150,212 188,246 Q150,262 112,246Z" fill="#f0b95e" {b}/><path d="M118,247 q6,7 11,0 q6,8 12,1 q6,8 12,0 q6,8 12,-1 q6,7 11,-1" fill="none" stroke="#b9792c" stroke-width="3" stroke-linecap="round"/><path d="M134,234 q16,-9 32,0" stroke="#fff0c8" stroke-width="4" fill="none" stroke-linecap="round"/>',f'<path d="M139,186 Q150,180 161,186 Q163,200 150,201 Q137,200 139,186Z" fill="#c2405e" stroke="{OUT}" stroke-width="3.5"/>'),
     'estornuda':('apuro',junto+mano(134,206)+mano(166,206),f'<path d="M206,186 l22,-8 M208,196 l26,2 M204,206 l20,10" stroke="#fff" stroke-width="9" stroke-linecap="round"/><path d="M206,186 l22,-8 M208,196 l26,2 M204,206 l20,10" stroke="#6bbce8" stroke-width="4.5" stroke-linecap="round"/>',''),
     'asombro':('normal',ab(-1)+ab(1),f'<path d="M248,60 l-4,34" stroke="#fff" stroke-width="16" stroke-linecap="round"/><path d="M248,60 l-4,34" stroke="#ff7a4d" stroke-width="9" stroke-linecap="round"/><circle cx="241" cy="112" r="8" fill="#fff"/><circle cx="241" cy="112" r="5" fill="#ff7a4d"/>',f'<ellipse cx="150" cy="191" rx="7" ry="9" fill="#c2405e" stroke="{OUT}" stroke-width="3.5"/>'),
     'regalo':('feliz',junto,f'<path d="M116,246 H184 V292 H116Z" fill="#ffd3e4" {b}/><path d="M110,238 H190 V252 H110Z" fill="#ff8fbe" {b}/><path d="M144,238 H156 V292 H144Z" fill="#7a6cf0" stroke="{OUT}" stroke-width="3"/><path d="M150,238 C132,214 118,230 150,238 C182,230 168,214 150,238Z" fill="#7a6cf0" {b}/>'+mano(114,272)+mano(186,272),None),
     'carino':('feliz',junto+mano(136,266)+mano(164,266),corazon(44,96,1.9)+corazon(262,74,2.3)+corazon(30,150,1.2),None),
     'saluda':('normal',ab(-1)+sube,f'<path d="M250,166 q8,8 6,20 M244,150 q18,12 18,36" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round"/>',f'<path d="M136,183 Q150,188 164,183 Q162,205 150,205 Q138,205 136,183Z" fill="#c2405e" stroke="{OUT}" stroke-width="3.5" stroke-linejoin="round"/>'),
     'piensa':('normal',ab(-1)+f'<path d="M188,236 C206,246 204,262 186,262 L160,226 L172,216Z" fill="url(#ropa)" {b}/>'+mano(166,214),f'<g fill="#fff" stroke="{OUT}" stroke-width="3"><circle cx="232" cy="96" r="6"/><circle cx="248" cy="76" r="9"/><circle cx="272" cy="48" r="15"/></g><path d="M265,48 h.1 M272,48 h.1 M279,48 h.1" stroke="{OUT}" stroke-width="5" stroke-linecap="round"/>',f'<path d="M142,190 h14" stroke="{OUT}" stroke-width="3.5" stroke-linecap="round"/>'),
     'triste':('normal',ab(-1)+ab(1),f'<path d="M98,130 l22,-8 M202,130 l-22,-8" stroke="{OUT}" stroke-width="4.5" stroke-linecap="round"/><path d="M88,174 q-6,10 0,14 q7,1 6,-6 q-1,-4 -6,-8Z" fill="#9fe0ff" stroke="{OUT}" stroke-width="2.5"/>',f'<path d="M138,194 Q150,183 162,194" fill="none" stroke="{OUT}" stroke-width="3.5" stroke-linecap="round"/>'),
     'bosteza':('sueno',ab(-1)+junto[:0]+f'<path d="M188,236 C206,246 204,262 186,262 L158,216 L172,206Z" fill="url(#ropa)" {b}/>'+mano(166,206),'',f'<ellipse cx="150" cy="192" rx="11" ry="12" fill="#c2405e" stroke="{OUT}" stroke-width="3.5"/>'),
    }[nombre]
    import re
    t=tsuno(base)
    # brazos: todo lo que va entre la blusa y el cuello marinero
    m=t.index('L188,272 Q150,284 112,272Z'); m=t.index('/>',m)+2; n=t.index('<path d="M116,222 L150,250')
    t=t[:m]+(brazo if nombre not in ('piensa','bosteza','estornuda') else '')+t[n:]
    if boca is not None:
        for q in (r'<path d="M140,187 Q145[^>]*/>',r'<path d="M136,183 Q150,188[^>]*/><path d="M142,199[^>]*/>',r'<ellipse cx="150" cy="191" rx="5"[^>]*/>',r'<path d="M134,194 q5[^>]*/>'):
            t,k=re.subn(q,lambda _:boca,t,count=1)
            if k: break
    if nombre in ('bosteza',): t=re.sub(r'<path d="M236,88 h20.*?stroke-linejoin="round"/><path d="M236,88 h20.*?stroke-linejoin="round"/>','',t)
    if nombre in ('estornuda',): t=re.sub(r'<path d="M236,98[^>]*/>','',t)
    # las manos junto a la cara van por delante de todo
    return t.replace('</svg>',(brazo if nombre in ('piensa','bosteza','estornuda') else '')+encima+'</svg>')
GESTOS=['lee','come','estornuda','asombro','regalo','carino','saluda','piensa','triste','bosteza']
if __name__=='__main__':
    for p in ['normal','parpadeo','feliz','sueno','apuro']:
        cairosvg.svg2png(tsuno(p).encode(),write_to=f'tsuno_{p}.png',output_width=330)
    for p in ['paso1','paso2','sentada1','sentada2','sentada_ojos','dormida']:
        cairosvg.svg2png(extra(p).encode(),write_to=f'tsuno_{p}.png',output_width=240)
    for p in GESTOS:
        cairosvg.svg2png(gesto(p).encode(),write_to=f'tsuno_{p}.png',output_width=240)
