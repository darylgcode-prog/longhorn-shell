# Tsuno con los colores del diseño «Colina»: pelo de cielo a pasto, uniforme verde y girasol
import cairosvg, tsuno as T
CAMBIO={'#8a7be0':'#2f6fe0','#6a86ea':'#3fa4f5','#ff9ec7':'#8be06a','#5a4bb0':'#1f4fae','#5468c8':'#2f86d8','#e67fb2':'#57b84a',
 '#7a6cf0':'#2a66d8','#3f6fb8':'#3f9a45','#35518f':'#2c7a36','#22386e':'#1d5a2a','#2a4688':'#256b30','#cfe3fb':'#dcf3d8','#6bbce8':'#ffd76a',
 '#9c3b2c':'#0f5f3a','#ff9a3c':'#2fae62','#ff8fbe':'#ffcf3a','#ffb7d5':'#ffe27a','#ff7fae':'#ffb21f','#ffd3e4':'#fff0b0','#3a2a55':'#16305e'}
def xp(s):
    for a,b in CAMBIO.items(): s=s.replace(a,b)
    return s
if __name__=='__main__':
    for f,ps,w in ((T.tsuno,['normal','parpadeo','feliz','sueno','apuro'],330),(T.extra,['paso1','paso2','sentada1','sentada2','sentada_ojos','dormida'],240),(T.gesto,T.GESTOS,240)):
        for p in ps: cairosvg.svg2png(xp(f(p)).encode(),write_to=f'xp/tsuno_{p}.png',output_width=w)
