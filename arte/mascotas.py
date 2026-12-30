# -*- coding: utf-8 -*-
"""Kai, Tora, Yoru, Hoshi y Ren (personajes propios), y el poder de cada mascota.

Todas parten del cuerpo de Tsuno (tsuno.py) y cambian pelo, cara, ropa y colores, así que
heredan todas sus poses. Los dibujos se convierten en imagen con resvg (cargo install resvg).

Uso:  python mascotas.py <resvg> [--a carpeta] [--hoja] [kai tora yoru hoshi ren tsuno]
"""
import math, os, re, subprocess, sys, types
sys.modules.setdefault('cairosvg', types.ModuleType('cairosvg'))  # tsuno.py lo pide; aquí no se usa
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tsuno as T
import tsuno_xp as XP

OUT = T.OUT
B = f'stroke="{OUT}" stroke-width="4" stroke-linejoin="round" stroke-linecap="round"'
B3 = f'stroke="{OUT}" stroke-width="3.5" stroke-linejoin="round" stroke-linecap="round"'
B45 = f'stroke="{OUT}" stroke-width="4.5" stroke-linejoin="round"'
PIEL = '#ffe3d3'


def _trozo(t, desde, hasta):
    i = t.index(desde)
    return t[i:t.index(hasta, i)]


# ---- las partes de Tsuno que cada personaje reemplaza, tal como salen de tsuno.py
_N, _S = T.tsuno('normal'), T.extra('sentada1')
ATRAS = _trozo(_N, '<path d="M150,40 C78,40', '\n')
PIERNAS = _trozo(_N, '<path d="M132,296', '\n')
FALDA = _trozo(_N, '<path d="M118,266', '\n')
FALDA_S = _trozo(_S, '<path d="M116,266 L92,296', '<path d="M118,224')
BLUSA = _trozo(_N, '<path d="M118,224', '\n')
CUELLO = _trozo(_N, '<path d="M116,222 L150,250', '<path d="M150,66 C98,66')
SOMBRA = _trozo(_N, '<path d="M80,140 Q90,122', '\n')
MEJILLA = '<ellipse cx="202" cy="184" rx="14" ry="8" fill="#ff8fa3" opacity=".55"/>'
CUERNOS = _trozo(_N, '<g><path d="M96,66', '\n<path d="M150,36 C86,34')  # cada cuerno ocupa dos líneas
_i = _N.index('<path d="M150,36 C86,34')
FRENTE = _N[_i:_N.index('\n', _N.index('<g transform="translate(208,92) rotate(14)">'))]
PIERNA = f'<path d="M-9,-6 L-7,26 H8 L9,-6Z" fill="{PIEL}"'
assert MEJILLA in _N and PIERNA in T.extra('paso1')


def _pestanas(cx):
    s = -1 if cx < 150 else 1
    return (f'<path d="M{cx+s*18},146 l{s*8},-5 M{cx+s*20},151 l{s*7},-1" stroke="{OUT}" stroke-width="3" stroke-linecap="round"/>',
            f'<path d="M{cx-17},162 l-5,5 M{cx+17},162 l5,5" stroke="{OUT}" stroke-width="3" stroke-linecap="round"/>')


def _grad(t, ident, colores):
    m = re.search(r'<(?:linear|radial)Gradient id="%s"[^>]*>(.*?)</(?:linear|radial)Gradient>' % ident, t, re.S)
    pasos = re.findall(r'offset="([^"]+)"', m.group(1))
    return t[:m.start(1)] + ''.join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in zip(pasos, colores)) + t[m.end(1):]


def vestir(t, c):
    """Cambia a Tsuno por el personaje `c` en cualquiera de sus poses."""
    if c is None:
        return t
    nuevas = {'ATRAS': (ATRAS, c['atras']), 'FALDA': (FALDA, c['falda']), 'FALDAS': (FALDA_S, c['falda_s']), 'BLUSA': (BLUSA, BLUSA + c.get('pecho', '')),
              'CUELLO': (CUELLO, c['cuello'] + '\n'), 'SOMBRA': (SOMBRA, c['sombra']), 'MEJILLA': (MEJILLA, MEJILLA + c.get('mejilla', '')),
              'CUERNOS': (CUERNOS, c.get('orejas', '')), 'FRENTE': (FRENTE, c['frente'])}
    # primero se marcan los lugares, después se cambian los colores del cuerpo, y al final entran las partes nuevas
    for k, (vieja, _) in nuevas.items():
        t = t.replace(vieja, f'\x00{k}\x00')
    if not c.get('pestanas', True):
        for cx in (113, 187):
            for p in _pestanas(cx):
                t = t.replace(p, '')
    if c.get('piernas'):
        t = t.replace(PIERNAS, PIERNAS.replace(PIEL, c['piernas'])).replace(PIERNA, PIERNA.replace(PIEL, c['piernas']))
    for a, b in c.get('colores', {}).items():
        t = t.replace(a, b)
    for k, v in c['grad'].items():
        t = _grad(t, k, v)
    for k, (_, nueva) in nuevas.items():
        t = t.replace(f'\x00{k}\x00', nueva)
    return t.replace('</defs>', c.get('defs', '') + '</defs>', 1)


def mano(x, y, r=10):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{PIEL}" {B}/>'


# ======================================================================== Kai, el pirata
KAI = dict(
    nombre='kai', pestanas=False,
    grad={'pelo': ['#40dcc6', '#1fb0cc', '#2a78d6'], 'atras': ['#229aa4', '#1a7fae', '#1f55a0'], 'iris': ['#7a3410', '#f08a24', '#ffd76a'],
          'ropa': ['#ea5a50', '#b02c3a'], 'falda': ['#3f4d80', '#232c52']},
    defs='<linearGradient id="gorro" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#46549e"/><stop offset="1" stop-color="#222a58"/></linearGradient>',
    colores={'#35518f': '#7a4a2a'},
    atras=f'<path d="M150,44 C82,44 56,92 60,146 C60,168 52,184 42,196 C56,199 66,195 73,188 C73,198 70,207 65,216 C80,214 91,207 97,198 L104,212 L196,212 L203,198 C209,207 220,214 235,216 C230,207 227,198 227,188 C234,195 244,199 258,196 C248,184 240,168 240,146 C244,92 218,44 150,44Z" fill="url(#atras)" {B45}/>',
    frente=(
        f'<path d="M150,40 C88,38 64,84 66,132 C66,152 62,168 54,182 C70,181 80,171 85,157 C87,161 90,164 94,165 C94,145 99,127 108,111 C110,124 117,131 128,134 C130,124 137,113 147,103 C151,117 162,128 176,133 C176,124 180,115 186,108 C192,124 200,137 212,146 C216,163 226,178 246,182 C238,168 234,152 234,132 C236,84 212,38 150,40Z" fill="url(#pelo)" {B45}/>'
        '<path d="M92,112 Q100,96 116,88 Q104,100 99,118Z M190,90 Q204,98 211,116 Q204,104 190,90Z" fill="#fff" opacity=".45"/>'
        # la pluma va detrás del sombrero
        f'<path d="M204,44 C212,16 240,0 270,8 C264,24 246,38 222,52Z" fill="#fff8ea" {B}/><path d="M214,44 Q238,22 262,12" stroke="#e2c79c" stroke-width="2.5" fill="none" stroke-linecap="round"/>'
        f'<path d="M40,74 Q64,62 88,38 Q118,8 150,8 Q182,8 212,38 Q236,62 260,74 Q254,92 228,86 Q190,68 150,68 Q110,68 72,86 Q46,92 40,74Z" fill="url(#gorro)" {B45}/>'
        '<path d="M57,81 Q110,60 150,60 Q190,60 243,81" fill="none" stroke="#ffd76a" stroke-width="5" stroke-linecap="round"/>'
        '<g transform="translate(150,35)" fill="none" stroke="#ffd76a" stroke-width="3.5" stroke-linecap="round"><circle cy="-10" r="3.5"/><path d="M0,-6 V10 M-6,-2 H6 M-10,3 Q-9,11 0,11 Q9,11 10,3"/></g>'),
    sombra='<path d="M82,150 Q98,138 108,120 Q114,138 128,144 Q138,126 147,112 Q158,134 176,143 Q180,128 186,118 Q198,138 214,154 L221,146 L221,122 Q190,84 150,88 Q100,86 80,122Z" fill="#eab49f" opacity=".55"/>',
    cuello=(f'<path d="M116,224 L126,212 H174 L184,224 L173,247 L160,229 H140 L127,247Z" fill="#a22a3a" {B}/>'
            f'<path d="M139,222 Q150,231 161,222 L158,245 Q150,251 142,245Z" fill="#fff8ea" {B3}/><circle cx="150" cy="229" r="4" fill="#ffd76a" stroke="{OUT}" stroke-width="2.5"/>'),
    pecho=(f'<path d="M136,222 L164,222 L170,268 Q150,273 130,268Z" fill="#fff8ea" {B3}/>'
           f'<path d="M113,258 Q150,270 187,258 L188,271 Q150,283 112,271Z" fill="#6b4226" {B}/><rect x="142" y="263" width="16" height="13" rx="3" fill="#ffd76a" stroke="{OUT}" stroke-width="3"/>'
           '<circle cx="123" cy="243" r="3" fill="#ffd76a"/><circle cx="177" cy="243" r="3" fill="#ffd76a"/>'),
    falda=(f'<path d="M118,266 L106,304 Q128,311 149,305 L150,290 L151,305 Q172,311 194,304 L182,266Z" fill="url(#falda)" {B}/>'
           '<path d="M108,297 Q128,304 148,298 M152,298 Q172,304 192,297" stroke="#ffd76a" stroke-width="3" fill="none"/>'),
    falda_s=(f'<path d="M116,266 L92,296 Q90,308 104,310 H196 Q210,308 208,296 L184,266Z" fill="url(#falda)" {B}/>'
             '<path d="M150,284 V310" stroke="#1a2040" stroke-width="3"/><path d="M95,301 Q150,309 205,301" stroke="#ffd76a" stroke-width="3" fill="none"/>'),
)

# ======================================================================== Tora, el peleador (tigre blanco)
RAYA = '#3f4660'
_oreja = (f'<path d="M72,84 C58,56 62,30 82,22 C104,28 120,46 126,66Z" fill="url(#pelo)" {B45}/><path d="M81,70 C74,54 77,42 86,37 C98,43 107,52 111,63Z" fill="#ffb7c8"/>'
          f'<path d="M66,50 l11,4 M64,64 l10,3" stroke="{RAYA}" stroke-width="4.5" stroke-linecap="round"/>')
TORA = dict(
    nombre='tora', pestanas=False,
    grad={'pelo': ['#ffffff', '#f3f6fd', '#cdd7ee'], 'atras': ['#e9edf8', '#cfd7ec', '#a9b6d8'], 'iris': ['#12408a', '#2f9bf0', '#b8ecff'],
          'ropa': ['#3cc892', '#1f8a66'], 'falda': ['#434a62', '#272c40']},
    colores={'#35518f': '#22252f', '#4a1f2e': '#0f2a5a', '#ffe9a0': '#dcf7ff'},
    piernas='#383f55',
    atras=f'<path d="M150,42 C84,42 58,90 60,144 C58,158 50,170 36,178 C50,183 62,181 71,174 C69,186 62,197 52,205 C70,208 85,201 95,190 L100,208 L200,208 L205,190 C215,201 230,208 248,205 C238,197 231,186 229,174 C238,181 250,183 264,178 C250,170 242,158 240,144 C242,90 216,42 150,42Z" fill="url(#atras)" {B45}/>',
    orejas=f'<g>{_oreja}</g><g transform="translate(300,0) scale(-1,1)">{_oreja}</g>',
    frente=(
        f'<path d="M150,40 C88,38 64,84 66,132 C66,150 60,164 48,174 C66,177 78,169 86,157 C88,163 92,167 96,169 C96,148 100,130 108,114 C110,126 118,134 128,138 C130,126 134,114 140,106 C142,118 146,128 150,134 C154,128 158,118 160,106 C166,114 170,126 172,138 C182,134 190,126 192,114 C200,130 204,148 204,169 C208,167 212,163 214,157 C222,169 234,177 252,174 C240,164 234,150 234,132 C236,84 212,38 150,40Z" fill="url(#pelo)" {B45}/>'
        f'<path d="M138,42 C134,22 146,11 161,15 C152,20 152,30 158,42Z" fill="url(#pelo)" {B}/>'
        f'<path d="M68,110 Q82,106 93,111 Q81,115 68,121Z M65,136 Q78,132 89,137 Q77,141 64,147Z M232,110 Q218,106 207,111 Q219,115 232,121Z M235,136 Q222,132 211,137 Q223,141 236,147Z M131,45 Q137,56 135,69 Q127,59 121,49Z M169,45 Q163,56 165,69 Q173,59 179,49Z" fill="{RAYA}"/>'),
    sombra='<path d="M84,160 Q100,140 108,122 Q114,138 128,146 Q134,128 140,114 Q146,130 150,142 Q154,130 160,114 Q168,128 172,146 Q186,138 192,122 Q202,140 216,160 L221,150 L221,122 Q190,84 150,88 Q100,86 80,122Z" fill="#eab49f" opacity=".55"/>',
    mejilla=f'<g transform="translate(205,179) rotate(-14)"><rect x="-11" y="-5" width="22" height="10" rx="3" fill="#fff5e0" stroke="{OUT}" stroke-width="2.5"/><path d="M-3,-5 v10 M3,-5 v10" stroke="#d9c7a0" stroke-width="2"/></g>',
    cuello=f'<path d="M123,224 Q150,238 177,224 L174,211 Q150,223 126,211Z" fill="#fff8ea" {B}/><path d="M150,230 v7" stroke="{OUT}" stroke-width="3" stroke-linecap="round"/>',
    pecho=('<path d="M150,236 V262" stroke="#166a4e" stroke-width="3"/><path d="M141,243 h18 M141,254 h18" stroke="#ffd76a" stroke-width="4.5" stroke-linecap="round"/>'
           f'<path d="M113,258 Q150,270 187,258 L188,272 Q150,284 112,272Z" fill="#e8483c" {B}/>'
           f'<path d="M126,270 l-7,25 l11,-3 l4,-20z M136,273 l1,21 l10,-5 l-3,-15z" fill="#e8483c" {B3}/>'),
    falda=(f'<path d="M118,266 L104,310 Q127,318 149,311 L150,292 L151,311 Q173,318 196,310 L182,266Z" fill="url(#falda)" {B}/>'),
    falda_s=(f'<path d="M116,266 L92,296 Q90,308 104,310 H196 Q210,308 208,296 L184,266Z" fill="url(#falda)" {B}/><path d="M150,286 V310" stroke="#1c2030" stroke-width="3"/>'),
)

# ======================================================================== Yoru, la ninja
ROJO = '#ee4a40'
_mascara = (f'<path d="M-24,-8 L-28,-32 L-10,-22 Q0,-25 10,-22 L28,-32 L24,-8 Q24,12 0,24 Q-24,12 -24,-8Z" fill="#fffaf0" {B3}/>'
            f'<path d="M-23,-26 l8,5 l-6,6z M23,-26 l-8,5 l6,6z M0,-17 l-3.5,7 h7z" fill="{ROJO}"/>'
            f'<path d="M-15,-3 q5,-6 11,-1 M4,-4 q6,-5 11,1" fill="none" stroke="{OUT}" stroke-width="3" stroke-linecap="round"/>'
            f'<path d="M-2.5,8 h5 l-2.5,3.5z" fill="{OUT}"/><path d="M-18,7 l7,2 M18,7 l-7,2" stroke="{ROJO}" stroke-width="2.5" stroke-linecap="round"/>')
YORU = dict(
    nombre='yoru',
    grad={'pelo': ['#7468dc', '#4a3ea8', '#2f2772'], 'atras': ['#4a3fa0', '#342b80', '#221c58'], 'iris': ['#7a1b6a', '#e04aa8', '#ffc0e0'],
          'ropa': ['#646a94', '#3d4268'], 'falda': ['#4a5078', '#2c3050']},
    colores={'#35518f': '#5a2a4a', '#4a1f2e': '#4a1040', '#ffe9a0': '#ffdcef'},
    piernas='#3d4268',
    atras=(f'<path d="M190,52 C234,34 278,64 278,124 C278,168 268,198 250,228 C250,200 244,182 232,170 C244,138 236,100 204,86Z" fill="url(#atras)" {B45}/>'
           '<path d="M216,70 Q258,98 252,172" stroke="#7468dc" stroke-width="3" fill="none" opacity=".55" stroke-linecap="round"/>'
           f'<path d="M150,44 C82,44 58,92 60,146 C60,170 62,190 68,208 L232,208 C238,190 240,170 240,146 C242,92 218,44 150,44Z" fill="url(#atras)" {B45}/>'
           f'<path d="M120,228 C96,220 74,232 48,222 C56,238 55,250 44,261 C72,267 100,255 126,247Z" fill="{ROJO}" {B}/><path d="M114,237 Q86,241 64,237" stroke="#b82c30" stroke-width="3" fill="none" stroke-linecap="round"/>'),
    frente=(
        f'<path d="M150,38 C88,36 64,82 66,132 C66,160 62,186 54,208 C70,206 80,195 84,181 L86,148 C92,142 98,130 102,116 C106,128 112,136 122,138 C126,128 130,118 132,106 C138,120 146,130 156,134 C160,126 164,116 166,104 C174,120 186,132 200,138 C204,134 208,126 210,118 C212,128 214,138 214,148 L216,181 C220,195 230,206 246,208 C238,186 234,160 234,132 C236,82 212,36 150,38Z" fill="url(#pelo)" {B45}/>'
        '<path d="M166,60 Q198,68 210,98 Q194,78 166,60Z" fill="#fff" opacity=".35"/>'
        f'<path d="M184,50 q9,-12 23,-6 q5,11 -5,20 q-13,3 -18,-14z" fill="{ROJO}" {B3}/>'
        f'<g transform="translate(96,74) rotate(-16) scale(.95)">{_mascara}</g>'),
    sombra='<path d="M86,150 Q94,144 102,126 Q108,140 122,148 Q128,134 132,118 Q142,136 156,144 Q162,132 166,116 Q178,136 200,148 Q206,140 210,128 L214,150 L221,146 L221,122 Q190,84 150,88 Q100,86 80,122Z" fill="#eab49f" opacity=".55"/>',
    cuello=(f'<path d="M108,216 Q150,206 192,216 Q202,228 192,240 Q150,259 108,240 Q98,228 108,216Z" fill="{ROJO}" {B}/>'
            '<path d="M116,231 Q150,249 184,231" stroke="#b82c30" stroke-width="3" fill="none" stroke-linecap="round"/>'),
    pecho=(f'<path d="M113,258 Q150,270 187,258 L188,272 Q150,284 112,272Z" fill="#8a7be0" {B}/>'
           f'<path d="M166,266 l13,-7 l3,15z M166,266 l-11,-5 l0,13z" fill="#a99cf0" {B3}/>'),
    falda=(f'<path d="M118,266 L100,300 Q150,314 200,300 L182,266Z" fill="url(#falda)" {B}/><path d="M105,292 Q150,305 195,292" stroke="#8a7be0" stroke-width="3.5" fill="none"/>'),
    falda_s=(f'<path d="M116,266 L92,296 Q90,308 104,310 H196 Q210,308 208,296 L184,266Z" fill="url(#falda)" {B}/><path d="M95,300 Q150,309 205,300" stroke="#8a7be0" stroke-width="3.5" fill="none"/>'),
)

# ======================================================================== Hoshi, la maga
def estrella(x, y, k=1.0, color='#fff', borde='#ffd76a'):
    return f'<path transform="translate({x},{y}) scale({k})" d="M0,-11 L3,-3 L11,0 L3,3 L0,11 L-3,3 L-11,0 L-3,-3Z" fill="{color}" stroke="{borde}" stroke-width="1.6" stroke-linejoin="round"/>'


HOSHI = dict(
    nombre='hoshi',
    grad={'pelo': ['#ffdc7c', '#ffb44c', '#ff8a5c'], 'atras': ['#f2b44c', '#ea9440', '#da6a4c'], 'iris': ['#0f6a4a', '#2fce7a', '#c8ffd0'],
          'ropa': ['#8466dc', '#52389e'], 'falda': ['#6248b6', '#3a2a7a']},
    defs='<linearGradient id="gorro" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8a6ae6"/><stop offset="1" stop-color="#46308e"/></linearGradient>',
    colores={'#35518f': '#52389e', '#4a1f2e': '#0f3a2a', '#ffe9a0': '#e2ffe2'},
    atras=f'<path d="M150,44 C82,44 56,92 60,146 C58,176 40,196 30,222 C27,246 44,263 61,256 C77,251 85,236 82,220 L88,226 L212,226 L218,220 C215,236 223,251 239,256 C256,263 273,246 270,222 C260,196 242,176 240,146 C244,92 218,44 150,44Z" fill="url(#atras)" {B45}/>',
    frente=(
        f'<path d="M150,40 C88,38 64,84 66,132 C66,156 62,174 54,190 C70,189 80,179 84,165 C86,145 92,129 100,115 C104,128 114,136 128,138 C126,127 128,116 134,105 C144,121 160,131 180,135 C178,127 180,118 184,110 C194,124 206,138 216,150 C218,168 228,185 246,190 C238,174 234,156 234,132 C236,84 212,38 150,40Z" fill="url(#pelo)" {B45}/>'
        '<path d="M92,118 Q98,104 112,96 Q102,108 99,124Z" fill="#fff" opacity=".5"/>'
        f'<path d="M30,80 C38,58 100,46 150,46 C200,46 262,58 270,80 C264,97 204,85 150,85 C96,85 36,97 30,80Z" fill="url(#gorro)" {B45}/>'
        f'<path d="M98,62 C108,32 128,-2 166,5 C194,9 212,24 228,17 C221,38 201,44 185,35 C192,48 198,56 202,63 C170,54 130,54 98,62Z" fill="url(#gorro)" {B45}/>'
        f'<path d="M99,57 C130,48 170,48 201,57 L203,67 C170,58 130,58 97,67Z" fill="#ffd76a" {B3}/>'
        + estrella(150, 31, 1.15, '#ffd76a', '#fff') + f'<circle cx="229" cy="20" r="7" fill="#ffd76a" {B3}/>'),
    sombra='<path d="M84,160 Q94,134 100,124 Q106,140 128,147 Q128,130 134,116 Q150,136 180,144 Q180,130 184,120 Q198,138 216,158 L221,150 L221,122 Q190,84 150,88 Q100,86 80,122Z" fill="#eab49f" opacity=".55"/>',
    cuello=(f'<path d="M110,214 Q150,226 190,214 L198,237 Q150,256 102,237Z" fill="#fff4e0" {B}/>' + f'<path transform="translate(150,238) scale(.95)" d="M0,-11 L3,-3 L11,0 L3,3 L0,11 L-3,3 L-11,0 L-3,-3Z" fill="#ffd76a" {B3}/>'),
    pecho='<path d="M113,261 Q150,273 187,261" stroke="#ffd76a" stroke-width="4" fill="none" stroke-linecap="round"/>',
    falda=(f'<path d="M118,266 L96,302 Q150,318 204,302 L182,266Z" fill="url(#falda)" {B}/><path d="M101,294 Q150,309 199,294" stroke="#ffd76a" stroke-width="3.5" fill="none"/>'
           + estrella(124, 284, .45, '#ffd76a', '#ffd76a') + estrella(150, 290, .45, '#ffd76a', '#ffd76a') + estrella(176, 284, .45, '#ffd76a', '#ffd76a')),
    falda_s=(f'<path d="M116,266 L92,296 Q90,308 104,310 H196 Q210,308 208,296 L184,266Z" fill="url(#falda)" {B}/><path d="M95,300 Q150,309 205,300" stroke="#ffd76a" stroke-width="3.5" fill="none"/>'
             + estrella(124, 286, .45, '#ffd76a', '#ffd76a') + estrella(150, 290, .45, '#ffd76a', '#ffd76a') + estrella(176, 286, .45, '#ffd76a', '#ffd76a')),
)

# ======================================================================== Ren, el samurái
ACERO = '#2a2f45'
REN = dict(
    nombre='ren', pestanas=False,
    grad={'pelo': ['#5c6888', '#38425f', '#212943'], 'atras': ['#3d4764', '#2a3350', '#181f36'], 'iris': ['#7a1220', '#e8483c', '#ffc4a8'],
          'ropa': ['#ffffff', '#dde4f2'], 'falda': ['#3f55a2', '#22306c']},
    colores={'#35518f': '#c9a070', '#4a1f2e': '#3a0a10', '#ffe9a0': '#ffe2d2'},
    piernas='#f6f6fa',
    atras=(f'<path d="M126,58 C100,46 70,32 60,6 C78,12 94,12 106,4 C103,17 110,26 123,26 C121,35 129,41 142,42Z" fill="url(#atras)" {B45}/>'
           f'<path d="M150,44 C82,44 56,92 60,146 C60,168 52,184 42,196 C56,199 66,195 73,188 C73,198 70,207 65,216 C80,214 91,207 97,198 L104,212 L196,212 L203,198 C209,207 220,214 235,216 C230,207 227,198 227,188 C234,195 244,199 258,196 C248,184 240,168 240,146 C244,92 218,44 150,44Z" fill="url(#atras)" {B45}/>'
           # la vaina de la espada asoma por detrás
           f'<path d="M122,258 L50,294" stroke="{OUT}" stroke-width="14" stroke-linecap="round"/><path d="M122,258 L50,294" stroke="{ACERO}" stroke-width="7" stroke-linecap="round"/><path d="M58,290 L50,294" stroke="#ffd76a" stroke-width="7" stroke-linecap="round"/>'),
    frente=(
        f'<path d="M150,40 C88,38 64,84 66,132 C66,152 62,170 54,186 C70,185 80,175 84,161 C90,151 96,137 98,119 C104,130 114,137 126,139 C132,128 142,114 150,98 C158,114 168,128 174,139 C186,137 196,130 202,119 C204,137 210,151 216,161 C220,175 230,185 246,186 C238,170 234,152 234,132 C236,84 212,38 150,40Z" fill="url(#pelo)" {B45}/>'
        '<path d="M92,100 Q104,78 132,68 Q110,84 101,108Z" fill="#fff" opacity=".28"/>'
        f'<path d="M118,50 q10,-14 26,-8 q4,12 -8,20 q-14,2 -18,-12z" fill="#fff8ea" {B3}/>'),
    sombra='<path d="M84,160 Q96,140 98,128 Q106,142 126,148 Q138,128 150,108 Q162,128 174,148 Q194,142 202,128 Q204,140 216,160 L221,150 L221,122 Q190,84 150,88 Q100,86 80,122Z" fill="#eab49f" opacity=".55"/>',
    cuello=f'<path d="M120,216 L150,254 L180,216 L171,209 L150,238 L129,209Z" fill="#2c3a78" {B}/>',
    pecho=(f'<path d="M113,256 Q150,268 187,256 L188,272 Q150,284 112,272Z" fill="{ACERO}" {B}/><path d="M144,262 h12 v12 h-12z" fill="#fff8ea" {B3}/>'
           f'<path d="M122,258 L146,246" stroke="{OUT}" stroke-width="12" stroke-linecap="round"/><path d="M122,258 L146,246" stroke="#e9e4f2" stroke-width="5.5" stroke-linecap="round"/>'
           f'<path d="M129,254.5 l3,5 M136,251 l3,5" stroke="{ACERO}" stroke-width="2.5" stroke-linecap="round"/><circle cx="121" cy="258.5" r="7" fill="#ffd76a" {B3}/>'),
    falda=(f'<path d="M118,264 L98,312 Q150,325 202,312 L182,264Z" fill="url(#falda)" {B}/><path d="M128,274 l-10,40 M150,276 v44 M172,274 l10,40" stroke="#1c2858" stroke-width="3"/>'),
    falda_s=(f'<path d="M116,266 L92,296 Q90,308 104,310 H196 Q210,308 208,296 L184,266Z" fill="url(#falda)" {B}/><path d="M128,276 l-12,30 M150,276 v32 M172,276 l12,30" stroke="#1c2858" stroke-width="3"/>'),
)
PERSONAJES = {'kai': KAI, 'tora': TORA, 'yoru': YORU, 'hoshi': HOSHI, 'ren': REN}


# ======================================================================== los poderes
def _brazos(pose):
    t = T.tsuno(pose)
    m = t.index('/>', t.index('L188,272 Q150,284 112,272Z')) + 2
    return t[m:t.index('<path d="M116,222 L150,250')]


COLGANDO_I = f'<path d="M112,234 C94,248 92,268 98,284 L116,282 C114,268 118,256 126,246Z" fill="url(#ropa)" {B}/>' + mano(107, 287, 9)
COLGANDO_D = f'<path d="M188,234 C206,248 208,268 202,284 L184,282 C186,268 182,256 174,246Z" fill="url(#ropa)" {B}/>' + mano(193, 287, 9)
JUNTO = f'<path d="M110,236 C92,250 96,272 118,276 L132,266 C122,262 118,254 126,246Z M190,236 C208,250 204,272 182,276 L168,266 C178,262 182,254 174,246Z" fill="url(#ropa)" {B}/>'
ARRIBA_D = f'<path d="M192,246 C216,238 232,214 236,192 L218,186 C212,204 198,218 178,228Z" fill="url(#ropa)" {B}/>' + mano(228, 184)
GOLPE_D = f'<path d="M184,232 C204,228 226,232 246,238 L242,258 C222,254 204,254 178,252Z" fill="url(#ropa)" {B}/>' + mano(252, 249, 11)
GRITO = f'<path d="M134,182 Q150,186 166,182 Q166,208 150,208 Q134,208 134,182Z" fill="#c2405e" {B3}/><path d="M141,201 Q150,194 159,201 Q150,209 141,201Z" fill="#ff8fa3"/>'
SERIA = f'<path d="M142,190 h16" stroke="{OUT}" stroke-width="3.5" stroke-linecap="round"/>'
CEJAS = f'<path d="M96,126 l24,9 M204,126 l-24,9" stroke="{OUT}" stroke-width="5" stroke-linecap="round"/>'
_BOCAS = (r'<path d="M140,187 Q145[^>]*/>', r'<path d="M136,183 Q150,188[^>]*/><path d="M142,199[^>]*/>', r'<ellipse cx="150" cy="191" rx="5"[^>]*/>', r'<path d="M134,194 q5[^>]*/>')


def armar(base, brazos, boca=None):
    """Una pose nueva: la cara de `base`, con otros brazos y otra boca. Deja marcado dónde van los efectos."""
    t = T.tsuno(base)
    m = t.index('/>', t.index('L188,272 Q150,284 112,272Z')) + 2
    t = t[:m] + brazos + t[t.index('<path d="M116,222 L150,250'):]
    if boca is not None:
        for q in _BOCAS:
            t, k = re.subn(q, lambda _: boca, t, count=1)
            if k:
                break
    t = re.sub(r'<g fill="#ffd76a" stroke="#fff" stroke-width="2">.*?</g>', '', t)  # las estrellitas de «feliz»
    i = t.index('</defs>') + 7
    return t[:i] + '\x01DETRAS\x01' + t[i:].replace('</svg>', '\x01ENCIMA\x01</svg>')


def efectos(t, detras='', encima='', velo=None):
    """Pone los efectos detrás y delante del personaje, y ensancha la hoja para que quepan."""
    if velo is not None:
        t = t.replace('\x01DETRAS\x01', f'\x01DETRAS\x01<g opacity="{velo}">').replace('\x01ENCIMA\x01', '</g>\x01ENCIMA\x01')
    return t.replace('\x01DETRAS\x01', detras).replace('\x01ENCIMA\x01', encima).replace('viewBox="0 0 300 340"', 'viewBox="-80 0 460 340"')


def racha(d, color='#5fd0ec', ancho=14):
    return (f'<path d="{d}" fill="none" stroke="#fff" stroke-width="{ancho}" stroke-linecap="round" stroke-linejoin="round"/>'
            f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{ancho / 2}" stroke-linecap="round" stroke-linejoin="round"/>')


def gota(x, y, r):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="#c4f5ff" stroke="#fff" stroke-width="2"/>'


def poder_kai(n):
    """Ráfaga marina: junta el viento en el puño y lo suelta de un golpe."""
    if n == 1:
        t = armar('normal', COLGANDO_I + ARRIBA_D, GRITO)
        e = (racha('M206,176 C204,150 236,138 254,156 C266,170 258,192 240,194', ancho=9) + racha('M196,150 Q226,118 268,140', ancho=7)
             + gota(272, 176, 4) + gota(214, 132, 3.5) + estrella(262, 126, .8, '#fff', '#6fd8ee'))
        return efectos(t, encima=CEJAS + e)
    t = armar('normal', COLGANDO_I + GOLPE_D, GRITO)
    if n == 2:
        e = (racha('M270,248 C290,214 336,212 354,238 C366,258 356,282 336,284 C320,285 311,271 320,260 C327,252 338,255 339,263')
             + racha('M272,218 Q312,194 364,204', ancho=10) + racha('M274,284 Q314,304 362,296', ancho=10) + gota(366, 252, 5) + gota(346, 304, 4) + gota(330, 196, 4))
    else:
        e = (racha('M268,248 C296,206 348,210 364,240 C374,262 362,290 340,291 C322,291 312,274 324,262 C332,254 343,258 344,266')
             + racha('M270,210 Q318,184 368,198', ancho=10) + racha('M272,292 Q320,312 368,300', ancho=10) + racha('M298,236 h20', ancho=7) + racha('M304,270 h18', ancho=7)
             + gota(356, 222, 4) + gota(366, 276, 5) + gota(318, 316, 4))
    return efectos(t, encima=CEJAS + e)


AURA = ('<linearGradient id="aura" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#e6fbff" stop-opacity=".95"/><stop offset=".5" stop-color="#5cc4ff" stop-opacity=".92"/>'
        '<stop offset="1" stop-color="#2f6cf0" stop-opacity=".8"/></linearGradient>')
BORDE_AURA = 'stroke="#2f7cf0" stroke-width="4" stroke-linejoin="round"' 
_LLAMA = ('M150,6 C140,40 100,44 96,84 C80,70 60,84 62,112 C40,110 28,140 44,166 C22,184 24,224 46,244 C32,272 48,312 84,326 C110,338 190,338 216,326 C252,312 268,272 254,244 C276,224 278,184 256,166 C272,140 260,110 238,112 C240,84 220,70 204,84 C200,44 160,40 150,6Z',
          'M150,22 C132,48 112,36 104,70 C92,52 64,60 70,96 C50,88 30,116 48,146 C24,160 18,206 44,228 C26,256 40,304 80,324 C108,338 192,338 220,324 C260,304 274,256 256,228 C282,206 276,160 252,146 C270,116 250,88 230,96 C236,60 208,52 196,70 C188,36 168,48 150,22Z')


def _rayo(x, y, k=1.0, giro=0):
    return f'<path transform="translate({x},{y}) rotate({giro}) scale({k})" d="M0,-18 L8,-4 L1,-2 L9,16 L-7,0 L0,-2Z" fill="#fff" stroke="#3f8cff" stroke-width="2" stroke-linejoin="round"/>'


def poder_tora(n):
    """Aura del tigre: junta fuerza y la suelta como una llama azul."""
    if n == 1:
        t = armar('parpadeo', JUNTO + mano(136, 262) + mano(164, 262), SERIA)
        d = ('<path d="M62,340 C52,300 78,292 86,268 C96,292 110,286 116,260 C128,292 150,280 150,252 C150,280 172,292 184,260 C190,286 204,292 214,268 C222,292 248,300 238,340Z" fill="url(#aura)" ' + BORDE_AURA + '/>'
             '<path d="M92,340 C88,314 104,308 110,292 C118,308 130,304 134,286 C142,306 150,300 150,282 C150,300 158,306 166,286 C170,304 182,308 190,292 C196,308 212,314 208,340Z" fill="#f4fdff" opacity=".7"/>')
        return efectos(t, detras=d, encima=CEJAS + estrella(58, 250, .8, '#fff', '#3f8cff') + estrella(244, 236, .7, '#fff', '#3f8cff') + estrella(226, 286, .5, '#fff', '#3f8cff'))
    t = armar('normal', _brazos('feliz'), GRITO)
    llama = _LLAMA[n - 2]
    d = (f'<path d="{llama}" fill="url(#aura)" {BORDE_AURA}/><g transform="translate(150,214) scale(.7) translate(-150,-214)"><path d="{llama}" fill="#f4fdff" opacity=".5"/></g>')
    if n == 2:
        e = _rayo(34, 120, 1.1, -18) + _rayo(272, 150, 1.0, 20) + estrella(20, 210, .9, '#fff', '#3f8cff') + estrella(284, 96, .8, '#fff', '#3f8cff') + estrella(56, 60, .6, '#fff', '#3f8cff')
    else:
        e = _rayo(22, 176, 1.0, 14) + _rayo(280, 104, 1.1, -16) + estrella(40, 96, .9, '#fff', '#3f8cff') + estrella(276, 214, .8, '#fff', '#3f8cff') + estrella(246, 50, .6, '#fff', '#3f8cff')
    return efectos(t, detras=d, encima=CEJAS + e)


def nube(circulos, borde='#a8a1d0', relleno='#efecfa'):
    """Humo: los círculos se dibujan dos veces, para que el borde quede solo por fuera."""
    return (''.join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{relleno}" stroke="{borde}" stroke-width="7"/>' for x, y, r in circulos)
            + ''.join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{relleno}"/>' for x, y, r in circulos)
            + ''.join(f'<path d="M{x - r * .5:.0f},{y + r * .35:.0f} q{r * .5:.0f},{r * .4:.0f} {r:.0f},0" fill="none" stroke="#d3cdea" stroke-width="4" stroke-linecap="round"/>' for x, y, r in circulos if r >= 34))


def poder_yoru(n):
    """Paso de sombra: hace la seña, se vuelve humo y aparece en otro lado."""
    if n == 1:
        t = armar('parpadeo', JUNTO + mano(141, 252) + mano(159, 252), SERIA)
        e = nube([(66, 318, 20), (92, 326, 16), (232, 318, 20), (208, 326, 16)]) + estrella(52, 250, .7, '#fff', '#b79cf0') + estrella(248, 240, .8, '#fff', '#b79cf0')
        return efectos(t, encima=e)
    if n == 2:
        t = armar('parpadeo', JUNTO + mano(141, 252) + mano(159, 252), SERIA)
        e = (nube([(84, 300, 42), (216, 300, 42), (150, 310, 46), (54, 262, 30), (246, 262, 30), (118, 270, 34), (182, 270, 34)])
             + nube([(34, 200, 16), (268, 188, 18), (62, 150, 12), (240, 138, 12)]) + estrella(20, 150, .7, '#fff', '#b79cf0') + estrella(284, 236, .8, '#fff', '#b79cf0'))
        return efectos(t, encima=e, velo='.42')
    t = armar('parpadeo', JUNTO, SERIA)
    e = (nube([(84, 296, 44), (216, 296, 44), (150, 304, 50), (64, 240, 38), (236, 240, 38), (110, 214, 44), (190, 214, 44), (150, 178, 46), (100, 150, 30), (200, 150, 30), (150, 124, 30)])
         + nube([(22, 196, 18), (280, 204, 16), (48, 116, 14), (254, 104, 16), (150, 78, 14)])
         + f'<g transform="translate(150,214) rotate(9) scale(1.25)">{_mascara}</g>' + estrella(40, 300, .8, '#fff', '#b79cf0') + estrella(268, 276, .7, '#fff', '#b79cf0') + estrella(206, 84, .6, '#fff', '#b79cf0'))
    return efectos(t, encima=e, velo='0')


def _petalo(x, y, giro, k, color):
    return f'<path transform="translate({x:.1f},{y:.1f}) rotate({giro:.0f}) scale({k})" d="M0,-9 C6,-9 8,-2 0,9 C-8,-2 -6,-9 0,-9Z" fill="{color}" stroke="#fff" stroke-width="1.2"/>'


def _ronda(desfase, rx, ry, cuantos=12):
    c = ['#ffb7d5', '#ff8fbe', '#ffd3e4']
    return ''.join(_petalo(150 + rx * math.cos(a), 178 + ry * math.sin(a), math.degrees(a) + 60, 1.9 if i % 2 == 0 else 1.4, c[i % 3])
                   for i, a in ((i, math.radians(i * 360 / cuantos + desfase)) for i in range(cuantos)))


BRILLO = '<radialGradient id="brillo" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="#ffb7d5" stop-opacity=".75"/><stop offset=".6" stop-color="#ffb7d5" stop-opacity=".3"/><stop offset="1" stop-color="#ffb7d5" stop-opacity="0"/></radialGradient>'


def poder_tsuno(n):
    """Lluvia de pétalos: le brillan los cuernos y los pétalos giran a su alrededor."""
    if n == 1:
        t = armar('parpadeo', JUNTO + mano(136, 262) + mano(164, 262))
        e = estrella(38, 16, 1.0, '#fff', '#ff8fbe') + estrella(262, 16, 1.0, '#fff', '#ff8fbe') + _petalo(60, 120, 30, 1.5, '#ffb7d5') + _petalo(246, 100, -20, 1.5, '#ff8fbe') + _petalo(24, 220, 70, 1.3, '#ffd3e4') + _petalo(280, 230, 110, 1.3, '#ffb7d5')
        return efectos(t, detras='<circle cx="150" cy="178" r="120" fill="url(#brillo)"/>', encima=e).replace('</defs>', BRILLO + '</defs>', 1)
    t = armar('feliz', _brazos('feliz'))
    d = '<circle cx="150" cy="178" r="168" fill="url(#brillo)"/>' + _ronda(0 if n == 2 else 15, 196, 150)
    e = _ronda(15 if n == 2 else 0, 128, 112, 8) + estrella(38, 16, 1.2, '#fff', '#ff8fbe') + estrella(262, 16, 1.2, '#fff', '#ff8fbe')
    # los pétalos de adelante no le tapan la cara
    e = ''.join(p for p in re.findall(r'<path[^>]*/>', e) if not (m := re.search(r'translate\(([\d.]+),([\d.]+)\)', p)) or not (95 < float(m.group(1)) < 205 and 100 < float(m.group(2)) < 215))
    return efectos(t, detras=d, encima=e).replace('</defs>', BRILLO + '</defs>', 1)


def _fugaz(x, y, k=1.0):
    """Una estrella que cae, con su estela."""
    return (f'<path d="M{x - 14 * k:.0f},{y - 34 * k:.0f} L{x:.0f},{y:.0f}" stroke="#fff" stroke-width="{6 * k:.1f}" stroke-linecap="round" opacity=".8"/>'
            f'<path d="M{x - 14 * k:.0f},{y - 34 * k:.0f} L{x:.0f},{y:.0f}" stroke="#ffe9a0" stroke-width="{2.6 * k:.1f}" stroke-linecap="round"/>' + estrella(x, y, k, '#ffd76a', '#fff'))


VARITA = (f'<path d="M222,194 L250,128" stroke="{OUT}" stroke-width="9" stroke-linecap="round"/><path d="M222,194 L250,128" stroke="#b9792c" stroke-width="4" stroke-linecap="round"/>'
          + f'<path transform="translate(252,120) scale(1.5)" d="M0,-11 L3,-3 L11,0 L3,3 L0,11 L-3,3 L-11,0 L-3,-3Z" fill="#ffd76a" {B3}/>')


def poder_hoshi(n):
    """Lluvia de estrellas: levanta la varita y caen estrellas a su alrededor."""
    brazos, varita = COLGANDO_I + ARRIBA_D, VARITA + mano(228, 184)  # la varita va delante del pelo
    if n == 1:
        t = armar('normal', brazos, GRITO)
        return efectos(t, encima=varita + estrella(280, 96, .7) + estrella(228, 100, .5) + estrella(284, 140, .5))
    t = armar('feliz', brazos)
    circulo = ('<ellipse cx="150" cy="326" rx="150" ry="13" fill="#ffe9a0" opacity=".45"/><ellipse cx="150" cy="326" rx="150" ry="13" fill="none" stroke="#ffd76a" stroke-width="3.5"/>'
               '<ellipse cx="150" cy="326" rx="112" ry="9" fill="none" stroke="#fff" stroke-width="2.5" stroke-dasharray="10 9"/>')
    lugares = [(-40, 70, 1.0), (16, 190, .8), (60, 40, .7), (-56, 250, .7), (300, 56, .9), (344, 170, 1.0), (286, 250, .7), (364, 290, .6), (20, 300, .5), (336, 30, .6)]
    if n == 3:
        lugares = [(x + (10 if i % 2 else -6), min(y + 46, 316), k) for i, (x, y, k) in enumerate(lugares)]
    return efectos(t, detras=circulo, encima=varita + ''.join(_fugaz(x, y, k) for x, y, k in lugares) + estrella(280, 96, .7) + estrella(228, 96, .5))


ESPADA = (f'<path d="M256,246 L350,222" stroke="{OUT}" stroke-width="11" stroke-linecap="round"/><path d="M258,245.5 L348,222.5" stroke="#f4f7ff" stroke-width="5.5" stroke-linecap="round"/>'
          f'<path d="M262,247 L340,227" stroke="#b7c4e4" stroke-width="2" stroke-linecap="round"/><path d="M260,236 l6,20" stroke="{OUT}" stroke-width="9" stroke-linecap="round"/><path d="M260,236 l6,20" stroke="#ffd76a" stroke-width="4" stroke-linecap="round"/>')


def _luna(x, k=1.0, opaco=1.0):
    return (f'<g transform="translate({x},190) scale({k})" opacity="{opaco}"><path d="M0,-96 C64,-58 64,58 0,96 C34,48 34,-48 0,-96Z" fill="#fff" stroke="#ffd76a" stroke-width="4" stroke-linejoin="round"/>'
            '<path d="M14,-60 C40,-28 40,28 14,60" fill="none" stroke="#ffe9a0" stroke-width="5" stroke-linecap="round"/></g>')


def poder_ren(n):
    """Corte de luna: desenvaina y el filo deja una media luna en el aire."""
    if n == 1:
        t = armar('parpadeo', JUNTO + mano(128, 260) + mano(150, 252), SERIA)
        return efectos(t, encima=estrella(108, 246, .9, '#fff', '#ffd76a') + racha('M60,300 q-20,6 -34,2', '#dfe6f2', 7) + racha('M240,300 q20,6 34,2', '#dfe6f2', 7))
    t = armar('normal', COLGANDO_I + GOLPE_D.replace(mano(252, 249, 11), '') + ESPADA + mano(252, 249, 11), GRITO)
    if n == 2:
        e = _luna(318, .82) + racha('M286,150 q16,-10 30,-12', '#ffe9a0', 6) + racha('M286,232 q18,6 30,14', '#ffe9a0', 6)
    else:
        e = _luna(292, .7, .45) + _luna(324, .98) + racha('M280,130 q20,-14 40,-16', '#ffe9a0', 6) + racha('M282,254 q22,10 40,20', '#ffe9a0', 6) + estrella(372, 110, .6) + estrella(366, 284, .5)
    return efectos(t, encima=CEJAS + e)


PODERES = {'kai': poder_kai, 'tora': poder_tora, 'yoru': poder_yoru, 'tsuno': poder_tsuno, 'hoshi': poder_hoshi, 'ren': poder_ren}


# ======================================================================== a imagen
POSES = [(T.tsuno, ['normal', 'parpadeo', 'feliz', 'sueno', 'apuro'], 300), (T.extra, ['paso1', 'paso2', 'sentada1', 'sentada2', 'sentada_ojos', 'dormida'], 200), (T.gesto, T.GESTOS, 200)]
ANCHO_PODER = 306  # 200 * 460 / 300: el personaje queda del mismo tamaño que en las demás poses


def dibujos(nombre):
    """(archivo, dibujo, ancho) de todo lo que se genera para esa mascota."""
    c = PERSONAJES.get(nombre)
    ropa = lambda t: vestir(t, c).replace('</defs>', AURA + '</defs>', 1) if c else t
    v = []
    if c:
        for f, poses, w in POSES:
            v += [(f'{nombre}_{p}.png', ropa(f(p)), w) for p in poses]
    v += [(f'{nombre}_poder{n}.png', ropa(PODERES[nombre](n)), ANCHO_PODER) for n in (1, 2, 3)]
    if nombre == 'tsuno':
        v += [(f'xp/{a}', XP.xp(t), w) for a, t, w in v]
    return v


def a_png(resvg, dibujo, destino, ancho):
    os.makedirs(os.path.dirname(destino), exist_ok=True)
    with open(destino + '.svg', 'w', encoding='utf-8') as f:
        f.write(dibujo)
    subprocess.run([resvg, '-w', str(ancho), destino + '.svg', destino], check=True)
    os.remove(destino + '.svg')


def hoja(resvg, carpeta, nombre, archivos, cols=6, celda=(200, 236), fondo='#7fb2e0'):
    """Una lámina con todas las poses, para mirarlas juntas."""
    filas = -(-len(archivos) // cols)
    t = f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{cols * celda[0]}" height="{filas * celda[1]}"><rect width="100%" height="100%" fill="{fondo}"/>'
    for i, a in enumerate(archivos):
        x, y = i % cols * celda[0], i // cols * celda[1]
        t += f'<image x="{x + 4}" y="{y + 4}" width="{celda[0] - 8}" height="{celda[1] - 8}" preserveAspectRatio="xMidYMax meet" xlink:href="{a}"/>'
    a_png(resvg, t + '</svg>', os.path.join(carpeta, f'hoja_{nombre}.png'), cols * celda[0])


if __name__ == '__main__':
    args = sys.argv[1:]
    resvg = args.pop(0)
    carpeta = os.path.dirname(os.path.abspath(__file__))
    if '--a' in args:
        i = args.index('--a')
        carpeta = os.path.abspath(args[i + 1])
        del args[i:i + 2]
    con_hoja = '--hoja' in args
    args = [a for a in args if a != '--hoja'] or [*PERSONAJES, 'tsuno']
    for nombre in args:
        v = dibujos(nombre)
        for archivo, dibujo, ancho in v:
            a_png(resvg, dibujo, os.path.join(carpeta, archivo), ancho)
        if con_hoja:
            hoja(resvg, carpeta, nombre, [a for a, _, _ in v if not a.startswith('xp/')])
        print(nombre, len(v), 'imágenes')
