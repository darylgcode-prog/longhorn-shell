# Longhorn Shell

Barra de tareas, menú Inicio, barra lateral y Explorer con estilo Longhorn para Windows 11 de 64 bits, en Rust.
No modifica archivos del sistema ni pide permisos de administrador.

- **Abrir:** ejecuta `longhorn.exe`.
- **Instalar:** abre `longhorn.exe` y elige «Instalar». Queda en `%LOCALAPPDATA%\Programs\Longhorn`, en el menú Inicio y en Configuración > Aplicaciones, desde donde se quita. No pide permisos de administrador. «Solo probar» lo usa desde donde está.
- **Si el antivirus lo bloquea:** Longhorn es nuevo y no lleva firma, así que Windows Defender a veces lo confunde con un virus y lo borra. Al instalar por primera vez se muestra cómo agregar su carpeta (`%LOCALAPPDATA%\Programs\Longhorn`) a las exclusiones, con un botón que abre Seguridad de Windows y otro que copia la carpeta; después queda en Configuración > Privacidad y seguridad. Es opcional y lo haces tú: el programa no toca el antivirus. Defender deja de revisar solo esa carpeta.
- **Actualizar:** cada seis horas pregunta a GitHub si hay una versión nueva y Tsuno avisa; con un clic se descarga, se comprueba su huella SHA-256 y se reinicia. A mano: clic derecho en la barra > «Buscar una versión nueva». Se apaga en «Efectos y sonidos».
- **Opciones:** clic derecho en la barra (barra lateral, fondo, iniciar con Windows, salir).
- **Inicio con Windows:** viene activado y se apaga en ese mismo menú. Deja `longhorn.exe` en una carpeta fija; si lo mueves, ábrelo una vez desde su nuevo lugar.
- **Tecla Windows** o **Ctrl+Esc:** este menú Inicio. **Win+E:** este Explorer. **Win+D:** ver el escritorio y volver. **Win+1 a 9:** los botones de la barra. **Win+Tab:** las ventanas en 3D. **Ctrl+L:** escribir una ruta.
- **Salir:** clic derecho en la barra > «Salir y volver a Windows 11».
- **Solo el Explorer:** `longhorn.exe --explorador "C:\ruta"`
- **Si la barra de Windows no vuelve:** Ctrl+Shift+Esc > Ejecutar nueva tarea > `longhorn.exe --restaurar` (con su ruta completa).

El programa escucha el teclado solo para detectar esos atajos. No guarda ni envía nada (ver `teclado` en `src/main.rs`).

## Diseños

Clic derecho en la barra > «Diseño: Longhorn o XP moderno…». Cambia al instante, sin reiniciar.

- **Longhorn:** vidrio oscuro, reflejos y aurora.
- **Colina (XP moderno):** barra azul, Inicio verde de dos columnas, ventanas claras con panel de tareas, un paisaje propio y Tsuno con uniforme verde. Inicio te saluda con la hora y el clima. Los temas de color también lo tiñen.

Al volver a Longhorn se recuperan el color y el fondo que tenías, salvo que hayas elegido otros entretanto.

## Juegos

Al abrir un juego, Longhorn se aparta solo: con el juego delante se detienen Tsuno, los pétalos, la Aurora, los sonidos y los avisos, y a pantalla completa además se ocultan las barras. Vuelve todo un par de segundos después de salir. Los recordatorios que se cumplan mientras juegas llegan al final.

Reconoce cualquier cosa a pantalla completa y los juegos en ventana instalados con Steam, Epic, Riot, Xbox, GOG, EA, Ubisoft, Rockstar, HoYoPlay y Roblox, o en una carpeta «Games» o «Juegos». A esos nunca les pinta el título. «Modo juego» sigue estando para ponerlo a mano.

## Configuración

Inicio > «Configuración», o clic derecho en la barra. Lo de Longhorn (diseño, color, barra lateral, efectos, Tsuno), el volumen y el brillo se cambian ahí mismo. Lo demás de Windows (cuentas, privacidad, actualizaciones…) abre su página oficial. Se puede escribir para buscar. La de Windows sigue en «Abrir la de Windows» y con Win+I.

Estas páginas son propias y no abren la de Windows:

- **Sonido** (Sistema > Sonido): por dónde suena y qué micrófono se usa, con un clic; volumen del micrófono y de cada programa que está sonando.
- **Pantalla** (Sistema > Pantalla): brillo, resolución y frecuencia. Un cambio queda a prueba: si no se confirma en 15 segundos, la pantalla vuelve sola a como estaba. Con varias pantallas se elige cuál.
- **Wi-Fi** (Red y Bluetooth > Wi-Fi): las redes a la vista, con su señal. Las que ya tienen clave guardada se conectan ahí mismo; para una nueva se abre el panel de Windows, que es el que pide la clave. Si Windows no deja ver las redes, falta permitir la ubicación a las aplicaciones de escritorio, y la página lleva a ese ajuste.
- **Aplicaciones instaladas** (Aplicaciones): los programas del equipo con su icono, versión y tamaño. «Desinstalar» pide confirmar con un segundo clic y abre el desinstalador del propio programa. Las aplicaciones de la Tienda se quitan desde la página de Windows.
- **Cuidado del equipo** (Sistema > Cuidado del equipo, o en la lista de programas de Inicio): cuánto queda libre en cada disco, la memoria en uso y la batería, y desde ahí:
  - **Limpieza:** archivos temporales y registros de errores con más de un día sin tocarse, y la papelera (que parte sin marcar). Muestra cuánto ocupa cada cosa, «Ver la lista completa» abre en el Bloc de notas todo lo que se borraría, archivo por archivo, y «Borrar» pide confirmar con un segundo clic. Lo que esté en uso se queda donde está. Los archivos del sistema, que piden permiso de administrador, siguen en el Liberador de espacio de Windows.
  - **Programas al encender:** qué parte solo con Windows, con un interruptor para cada uno. Desactivar no desinstala ni borra nada: se vuelve a activar con el mismo clic. Lo que vale para todos los usuarios se cambia en el Administrador de tareas, y las aplicaciones de la Tienda, en la página de Windows.
  - **Energía:** el modo (mejor eficiencia, equilibrado o mejor rendimiento) y los planes de energía del equipo, con un clic.

«Pintar los títulos de los programas» colorea la barra de título de los programas que usan la normal de Windows. Los que dibujan la suya, como los navegadores, no cambian.

### Estilos

Configuración > «Estilos», o clic derecho en la barra > «Editor de estilos…». Una maqueta del escritorio muestra el resultado al instante; se toca una parte para editarla: barra, Inicio, barra lateral, Explorador, Configuración, paneles, conversación, y fotos y videos.

- Cada parte puede llevar su propio diseño (Longhorn o Colina), color, transparencia, esquinas y letra. Lo que no se cambia se hereda de «Todo».
- «Estilos listos» pone uno hecho de una vez: Luna, Oliva y Plateado, los tres de XP, o el vidrio de Longhorn.
- «Deshacer» (o Ctrl+Z) vuelve paso a paso, y «Restablecer» deja la parte como «Todo». Los estilos se guardan con nombre.

### Aspecto de Windows

La ventana de Configuración de Windows 11 es de Microsoft y no se puede rediseñar por dentro sin tocar archivos del sistema. Longhorn le cambia lo que acepta desde afuera: transparencia, color del borde y esquinas; al salir la deja como estaba. El modo claro u oscuro y el color de énfasis sí la tiñen por dentro, y valen para todo Windows: se conservan al salir y «Volver a los colores que tenía Windows» los devuelve. Win+I puede abrir la Configuración de Longhorn si lo activas en «Escritorio y barra».

### Vestir a Windows

En Configuración > Aspecto de Windows, cuatro interruptores (apagados al instalar) llevan el estilo de Longhorn a partes que son de Windows: los cursores (flecha, mano y espera propias), los sonidos del sistema, la imagen de la pantalla de bloqueo y el protector de pantalla (la aurora en movimiento, con la hora). Al apagar cada uno, o al desinstalar, vuelve lo que había antes.

### En lugar de las piezas de Windows 11

Estas partes de Windows 11 ya no asoman; cada una se puede apagar en Configuración > Aspecto de Windows:

- **Barra en las otras pantallas:** con dos o más monitores, cada uno lleva su barra de Longhorn, con Inicio, las ventanas que están en esa pantalla y la hora. La de Windows deja de aparecer ahí.
- **Pantalla de apagado:** al apagar, reiniciar o cerrar sesión, el escritorio se va a gris y aparecen los botones grandes. Se maneja con el mouse o con las flechas, Enter y Esc.
- **Indicador de volumen:** el que sale al usar las teclas de volumen.
- **Alt+Tab:** un cuadro con los iconos de las ventanas y el nombre de la elegida. Con un juego delante, vuelve el de Windows.
- **Avisos de los programas:** salen como globos en la esquina. Un clic abre el programa que avisó. Los avisos con botones (una llamada, un recordatorio) se dejan como los muestra Windows, para poder contestarlos. Todo se lee en el equipo y nada sale de él.
- **Esquinas de las ventanas:** rectas, pequeñas o redondas en las ventanas de casi todos los programas.

## Accesorios

Programas propios, con el diseño de Longhorn, en lugar de los de Windows:

- **Ejecutar:** Win+R o Inicio > «Ejecutar…». Acepta lo mismo que el de Windows (programas, carpetas, direcciones, `%APPDATA%`…), recuerda lo último que se escribió y avisa ahí mismo si no encuentra algo. Con la flecha abajo se recorren los anteriores. En Configuración > Escritorio y barra se devuelve Win+R al de Windows.
- **Calculadora Longhorn:** en la lista de programas de Inicio. Las cuatro operaciones, porcentaje, raíz, cuadrado y memoria; se usa con el mouse o con el teclado.
- **Bloc de notas Longhorn:** en la lista de programas de Inicio. Abre y guarda archivos de texto respetando su codificación, con deshacer, buscar, ajuste de línea y tamaño de letra. **Imprime** con Archivo > «Imprimir…» o Ctrl+P: la impresora, las copias y las páginas se eligen en la ventana de Windows (si marcaste un trozo, se puede imprimir solo eso). Sale con la letra del tamaño que se ve en la pantalla, el nombre del archivo arriba y el número de página abajo.
- **Buscar:** Inicio > «Buscar», o clic derecho en Tsuno > «Buscar un archivo…». Encuentra archivos y carpetas por una parte del nombre mientras escribes; se elige el tipo (documentos, imágenes, música y videos, carpetas, programas) y dónde (tus cosas, Escritorio, Documentos, Descargas o todo el equipo). Tsuno va contando cómo le va. Doble clic o Enter abre; Ctrl+Enter abre la carpeta donde está; el clic derecho trae el menú de Windows. Un clic en el título de una columna ordena. Busca por nombre, no dentro de los archivos, y no mira carpetas ocultas ni del sistema.
- **Reproductor Longhorn:** en la lista de programas de Inicio. No abre archivos: muestra y maneja lo que ya esté sonando en Spotify, en el navegador o en cualquier programa que avise a Windows de su música. Carátula, título, avance (se puede saltar a otra parte de la canción si el programa lo permite), anterior, pausa, siguiente y el volumen del equipo. Trae cuatro pieles propias al estilo de los reproductores de la época de XP (Laguna, Plata, Oliva y Vidrio), que se cambian con «Piel» o con el clic derecho, y un alfiler para dejarlo siempre a la vista. Las luces se mueven con el volumen de lo que suena; no son un análisis de las frecuencias.
  - **Pieles de Windows Media Player (.wmz):** el Reproductor también se viste con las pieles clásicas de Windows Media Player. Longhorn no trae ninguna: se agregan desde «Piel» o el clic derecho > «Agregar una piel de Windows Media Player (.wmz)…», o soltando el archivo sobre el Reproductor; quedan en su carpeta de pieles y se eligen desde el mismo menú, que además cambia el tamaño (100 a 300 %). La piel se ve con su forma y funcionan sus botones, sus barras de avance y de volumen, sus textos y sus cajones, incluidos los que se abren deslizándose. En las pieles de varias ventanas (las que traen ecualizador, lista o visualización aparte) se abre la ventana principal; las otras aparecen encima de ella y su botón de cerrar vuelve a la principal.
  - **Los programitas de cada piel** (lo que abre un cajón o cambia un texto) no se entregan al motor de Windows: los corre un intérprete propio, hecho para esto, que solo les deja mover las piezas de la piel y pedir lo mismo que un botón (pausa, siguiente, volumen), y eso último solo cuando haces clic. No pueden leer ni escribir archivos, abrir direcciones ni usar otros programas, y tienen tope de tiempo y de memoria. El archivo .wmz se lee en memoria, sin extraer nada al disco.
  - **Lo que queda de adorno:** el ecualizador, el balance, la lista de canciones (muestra solo la que suena), el video y la elección de efectos, porque aquí la música la toca otro programa. Las imágenes animadas se ven quietas, y lo que una piel quiere recordar dura mientras está puesta.

Cada uno es una ventana aparte: se ve en la barra con su propio icono y se cierra sin afectar al resto.

## Buscador de Inicio

Abre Inicio y escribe:

- **Un programa:** acepta iniciales y letras salteadas (`vsc`, `wrd`) y no importan las tildes.
- **Una cuenta:** `15000+19%`, `(3,5+2)*4`, `2^10`. Enter copia el resultado.
- **`>` y una orden:** bloquear, suspender, captura, papelera, widgets, modo juego y otras. Con `>` solo se ven todas.

## Anclar a la barra

- **Programa abierto:** clic derecho en su botón > «Anclar a la barra».
- **Desde Inicio, el escritorio o el Explorer:** clic derecho > «Anclar a la barra», o arrastra el archivo, programa o carpeta hasta la barra.
- **Ordenar:** arrastra cualquier botón a cualquier lugar. Los vecinos se corren deslizándose y el botón cae donde lo sueltes, aunque el mouse se salga de la barra o pases de largo la punta. Un anclado se mueve con todas sus ventanas, y las ventanas de un mismo programa anclado cambian de lugar entre ellas. El orden de los anclados se guarda; el lugar de las ventanas sin anclar dura mientras estén abiertas. **Quitar:** clic derecho > «Desanclar de la barra».
- La primera vez se traen los programas que tenías anclados en Windows. Los de la Tienda hay que anclarlos de nuevo.
- **Programas que se actualizan solos:** los de la Tienda y los instalados como paquete (Claude, Spotify) cambian de carpeta con cada versión. Longhorn los reconoce por su nombre interno, así que el botón anclado conserva su icono y sigue abriendo el programa; los anclados antiguos que quedaron apuntando a una carpeta vieja se reparan solos al iniciar.
- **Tareas del programa:** el clic derecho en un botón de la barra muestra arriba las tareas propias de ese programa, las mismas que ofrece en Windows: en Chrome, «Nueva ventana» y «Nueva ventana de incógnito»; en Edge, «Nueva ventana InPrivate»; en otros, las suyas. Longhorn toma solo las tareas: no lee ni muestra las listas de sitios o archivos recientes.

## Movimiento y sonidos

Clic derecho en la barra > «Movimiento y sonidos…». Cada cosa se enciende y apaga por separado:

- **Fondo Aurora vivo:** cintas de luz que cambian con la hora y con el volumen de lo que suena. Se detiene en modo juego, con batería y cuando un programa lo tapa entero. Viene apagado porque reemplaza a tu fondo; al elegir una imagen se apaga solo. Va en el monitor principal.
- **Miniaturas en vivo:** pasa el mouse por un botón de la barra. Clic la abre, la X la cierra.
- **Reflejos y animaciones:** el brillo que sigue al mouse, Inicio saliendo de la barra, los destellos, los dos saltitos de un programa anclado recién pulsado y el botón de una ventana nueva, que entra creciendo. También se apagan si desactivas las animaciones en Windows.
- **Colores según la canción que suena:** mientras suena música con carátula, toda Longhorn (barra, Inicio, ventanas, widgets y accesorios) se tiñe con sus colores, y cambia de a poco con cada canción. En pausa se quedan unos segundos y después vuelven tu tema o el color de tu fondo. Si eliges un color a mano, esa canción deja de mandar; manda de nuevo la siguiente. En modo juego no cambia nada.
- **La música se mueve:** en la barra aparece la carátula de lo que suena, con un resplandor y unas barritas que bailan con el volumen de verdad; un clic ahí la pausa o la sigue. En el panel rápido y en el widget de música un disco asoma tras la carátula y gira, y la línea de avance ondula mientras suena y se aplana en pausa. Se queda quieta con batería, en modo juego y si desactivas las animaciones en Windows.
- **Carpetas del color del tema:** en el escritorio y en el Explorador de Longhorn las carpetas toman el color del tema: el de tu fondo, el que elegiste o el de la canción que suena. Las que personalizaste con un color propio lo conservan. Apagado, vuelve el ámbar de siempre.
- **Las carpetas se abren y asoman lo que guardan:** al dejarles el mouse encima un instante, la tapa baja y suben hasta tres cosas de adentro: fotos con su miniatura, documentos con su icono o subcarpetas; una carpeta vacía se abre vacía. Los .zip son una carpeta con cierre, que se corre y deja ver qué archivos trae (solo se leen los nombres: nada se descomprime). Lo que está solo en la nube no se descarga. No se mueven en modo juego ni si desactivas las animaciones en Windows.
- **Ventanas en 3D:** Win+Tab recorre y al soltar la tecla Windows elige. Desde Inicio, «Ventanas en 3D» la deja abierta: rueda o flechas, Enter o clic. Son retratos de cada ventana, no video.
- **Tsuno paseando:** camina sobre la barra, se sienta en el borde de las ventanas, baila con la música y se duerme si no estás. Se la puede tomar y soltar donde sea; clic derecho para guardarla.
- **Sonidos:** originales, calculados por el programa.
- **Animación al iniciar:** un clic la salta.

## Tsuno

Tiene energía, ánimo y cariño, y se guardan entre un día y otro. No se enferma ni reclama si no estás.

- **Mimos:** pásale el mouse por la cabeza de lado a lado. Un clic la saluda.
- **Clic derecho:** conversar, buscar un archivo, darle una empanada, jugar a la pelota (la pelota también se toma y se lanza), mostrar su poder, ver cómo está y cambiar de mascota.
- **Otras mascotas:** clic derecho > «Cambiar de mascota…», o Configuración > «Mascota». Están Tsuno, Kai el pirata, Tora el peleador, Yoru la ninja, Hoshi la maga y Ren el samurái. Es la misma compañera con otra figura: conserva la energía, el ánimo y los recuerdos, y cambian el saludo, la forma de hablar y el poder.
- **Poderes:** clic derecho > «Mostrar su poder», y a veces lo hacen por su cuenta. Tsuno, lluvia de pétalos; Kai, ráfaga marina; Tora, aura del tigre; Yoru, paso de sombra (desaparece en humo y aparece en otro lado); Hoshi, lluvia de estrellas; Ren, corte de luna.
- **Son personajes propios:** ninguno copia a un personaje existente. Se dibujan por código con `arte/tsuno.py` y `arte/mascotas.py`.
- **Hay una sola Tsuno:** en modo anime, la quieta de la barra lateral aparece solo si guardas a la que camina. Tiene el mismo menú, con «Que salga a pasear».
- **Cuando no se ve** (ventana maximizada o guardada), los recordatorios y los avisos de versión llegan en un cartelito en la esquina.
- **Mientras trabajas** se queda sentada o leyendo y habla poco; con el escritorio libre pasea, sigue el mouse y propone juegos.
- **Lo que nota:** descargas terminadas, discos conectados, batería, procesador a tope, música, clima, carpetas muy llenas y si llevas mucho rato sin pausa. De Descargas y el Escritorio mira solo los nombres de los archivos, y no salen de tu computador.
- **Regalos:** encuentra uno al día, hasta completar doce.

### Conversar

Sin internet entiende: «abre Excel», «abre descargas», «recuérdame en 20 minutos sacar el pan», «recuérdame mañana a las 9 llamar», «anota…», «pausa la música», «volumen al 40%», «15000+19%», «qué hora es», «qué tiempo hace», «me llamo…», «recuerda que…», «qué recuerdas», «olvida todo».

Para conversar de cualquier tema, en la hoja «IA» se elige una, si quieres (viene sin ninguna):

- **Ollama:** un modelo en tu propio computador. Gratis, y nada sale de tu equipo.
- **Claude con tu clave:** la clave se crea en platform.claude.com y el uso se cobra a tu cuenta de Anthropic. Se guarda cifrada por Windows para tu usuario. Se envía lo que conversen, tu nombre, la hora, cómo está Tsuno y lo que le pediste recordar; nunca archivos ni la pantalla.

Una IA puede equivocarse. Los recuerdos se borran uno a uno en la hoja «Tsuno».

## Bandeja

Junto al volumen aparecen los iconos de los programas en segundo plano. Clic, doble clic y clic derecho hacen lo mismo que en Windows; la flecha muestra los demás. Los de programas abiertos como administrador pueden no responder: Windows no deja que otro programa les mande clics.

## Escritorio Longhorn

Muestra los mismos archivos de tu escritorio, con las carpetas personalizadas. No mueve nada: solo oculta los iconos de Windows mientras está encendido y los devuelve al salir. La primera vez copia el orden que ya tenías.

- **Apagarlo:** clic derecho en el escritorio > «Volver al escritorio de Windows», o clic derecho en la barra > «Escritorio Longhorn».
- **Ocultar los iconos:** clic derecho en el escritorio > «Ocultar los iconos». Los archivos siguen en su carpeta; el mismo menú los muestra de nuevo.
- **Widgets:** clic derecho en el escritorio > «Widgets…». Hay reloj, calendario, música, letras, notas y Tsuno. Se arrastran con el mouse; clic derecho para quitarlos.
- **Letras:** se buscan en lrclib.net. Solo con ese widget puesto se envía el título y el artista de lo que suena.
- **Teclas:** flechas, Enter, F2, Supr, F5, Ctrl+A/C/X/V, y una letra para saltar.
- Con varios monitores, los iconos quedan en el principal.

## Carpetas

Mientras Longhorn está abierto, las carpetas y discos que abras desde el escritorio u otros programas usan su Explorer. Al salir, vuelven al de Windows. Se desactiva con clic derecho en la barra > «Abrir las carpetas con Longhorn». Solo cambia el registro de tu usuario (`HKCU\Software\Classes\Directory` y `Drive`).

Antes de borrar `longhorn.exe`, sal del programa. Si las carpetas quedaran sin abrir, ejecuta `longhorn.exe --restaurar`.

## Longhorn Anime

Clic derecho en la barra > «Modo anime», o en el panel rápido. Pone el tema Sakura, el fondo ilustrado, los pétalos y a Tsuno en la barra lateral. Al apagarlo vuelven tu color y tu fondo. Las mascotas y el fondo son dibujos originales de este proyecto (`arte/`).

## Fondos de pantalla

El botón de la foto al pie de la barra lateral, o clic derecho en la barra > «Elegir fondo de pantalla…».

- **Wallhaven:** busca (mejor en inglés), filtra y pulsa «Poner de fondo». Solo muestra contenido apto para todo público y del tamaño de tu pantalla o mayor. Permite 45 búsquedas por minuto.
- **Mis fondos:** lo descargado queda en Imágenes\Fondos Longhorn. Puedes agregar ahí tus propias imágenes.
- «Volver a mi fondo anterior» devuelve el que tenías antes de Longhorn.
- Las imágenes son de sus autores: úsalas en tu equipo, no para publicarlas ni venderlas.

### Efecto al cambiar el fondo

Clic derecho en la barra > «Efecto al cambiar el fondo…», o el botón «Efecto» en la ventana de fondos: Aurora, Círculo, Pétalos, Fundido o ninguno. En automático usa Aurora, y Pétalos en modo anime. Se ve detrás de tus ventanas y los colores de Longhorn cambian a la par.

- No aparece en modo juego ni con una ventana maximizada: el fondo cambia igual, sin efecto.
- Mientras dura (uno o dos segundos) los iconos del escritorio quedan tapados. Solo se ve en el monitor principal.

## Panel rápido, Repisa y módulos

- **Panel rápido:** clic en el parlante de la barra. Volumen, brillo, música, modo juego e historial del portapapeles (se guarda solo en memoria, salvo lo que fijes con el pin). Bajo el volumen dice por dónde suena; un clic ahí abre la lista de salidas (parlantes, audífonos, pantalla) y se cambia con otro clic.
- **Sistema:** un clic abre el Administrador de tareas.
- **Módulos:** el engranaje de la barra lateral elige cuáles se ven y en qué orden. Se desplaza con la rueda.
- **Repisa:** suelta archivos de distintas carpetas y luego usa «Arrastrar todo». Guarda dónde están, no los copia. Clic derecho quita uno.
- **Clima:** de Open-Meteo. Solo se envía la ciudad que escribas.

## Barra lateral y colores

- El botón » de la barra lateral la oculta; vuelve al llevar el mouse al borde derecho de la pantalla. También se elige con clic derecho en la barra: siempre visible, al acercar el mouse, o sin barra lateral. El botón del alfiler la fija de nuevo.
- Muestra todas las unidades con su espacio libre. Un clic abre la unidad.
- Los círculos de abajo cambian el tema. «Color según el fondo» lo toma de tu fondo de pantalla y se actualiza solo.
- Lo mismo está en clic derecho sobre la barra de tareas.

## Explorer 2030

| Tecla | Hace |
|---|---|
| Espacio | Vista previa (flechas para pasar) |
| Ctrl+F | Buscar por nombre, también en subcarpetas |
| Alt+Enter | Propiedades de lo elegido; sin nada elegido, de la carpeta |
| Ctrl+T, Ctrl+W, Ctrl+Tab | Abrir, cerrar y cambiar de pestaña |
| Clic con la rueda | Abrir carpeta en pestaña nueva |
| F3, Tab | Dos paneles, pasar de uno a otro |
| F2 | Renombrar; con varios elegidos, en lote |
| Ctrl+Z | Deshacer el último renombrado |
| Ctrl+Shift+N | Nueva carpeta |
| Ctrl+H | Mostrar archivos ocultos |
| Supr, Shift+Supr | Papelera, borrar para siempre |

El botón «Vidrio» cambia la transparencia. Los botones que no caben en el ancho de la ventana quedan en «…».

### Ordenar y buscar

- **Ordenar:** el botón «Ordenar», o clic derecho en el fondo > «Ordenar por», sirve en todas las vistas menos en Pilas: por nombre, fecha, tipo o tamaño, y de menor a mayor o al revés. En Detalles también se ordena desde los títulos de las columnas. El orden vale para todas las carpetas y se recuerda.
- **La búsqueda sigue al disco:** lo que se borra, cambia de nombre o aparece se refleja en los resultados sin buscar de nuevo, y lo que tenías elegido sigue elegido. En las carpetas de red depende de que el otro equipo avise de los cambios; si no, F5.
- **Clic derecho en resultados de varias carpetas:** abrir, cortar, copiar, eliminar y propiedades alcanzan a todos los elegidos. «Crear acceso directo» no aparece, porque no habría un lugar claro donde dejarlos.
- **Barra de desplazamiento:** se arrastra con el mouse; un clic fuera de ella salta a ese punto.

### Comprimidos

- **Se abren como carpetas:** .zip, .7z, .rar, .tar (y .tar.gz, .tgz, .tar.xz, .tar.bz2, .tar.zst), .iso y los de un solo archivo (.gz, .xz, .bz2, .zst). También los cómics .cbz, .cbr, .cb7 y .cbt, y los partidos en trozos, por el primero (.7z.001). Por dentro son de solo lectura: se entra a sus carpetas y cualquier archivo se abre con doble clic.
- **El dibujo** es la carpeta con cierre de Longhorn, con una marquita que dice qué es (7Z, RAR, TAR, ISO…). Al dejarles el mouse encima corren el cierre; los .zip, .7z y .rar además asoman lo que guardan.
- **«Extraer todo»** los descomprime en una carpeta nueva al lado, con su nombre, sin pisar nada de lo que ya existe. Abajo a la derecha se ve cuánto lleva, con una equis para detenerlo (no deja nada a medias). Al terminar, la ventana pasa a la carpeta nueva.
- **Con contraseña** aparece el botón «Escribir la contraseña…». Longhorn la recuerda mientras siga abierto y no la guarda en ningún archivo.
- **En el escritorio** también se abren con doble clic, en el Explorador.
- Todavía no se pueden crear comprimidos ni cambiar lo que tienen dentro.

### Panel izquierdo

Las filas de «Lugares» (también la Papelera) y las de «Unidades» se cambian de puesto arrastrándolas con el mouse. El orden queda guardado, y las unidades de «Este equipo» lo siguen.

Arrastrar archivos hasta una de esas filas los lleva ahí; hasta la Papelera, los elimina (se pueden recuperar). La Papelera del escritorio de Longhorn también los recibe.

### Red

- **«Red»**, bajo «Este equipo», junta las unidades de red, las ubicaciones de red guardadas en Windows y los equipos que se ven. Al entrar a un equipo aparecen sus carpetas compartidas.
- **Las unidades de red** salen también en «Este equipo» con su nombre de Windows («fotos (\\\\servidor) (Z:)») y su espacio libre. Las que Windows recuerda pero no logró conectar llevan una equis: al abrirlas se conectan.
- **Si no aparece ningún equipo**, es que Windows no los busca: pasa cuando la red está marcada como pública o cuando se llega por una VPN. Escribe `\\nombre-del-equipo` (o su dirección) en la barra de dirección; Longhorn lo anota y queda en «Red». Clic derecho > «Quitar de esta lista» lo borra.
- **«Conectar unidad de red…»** abre la ventana de Windows para darle una letra a una carpeta compartida.
- **Si un sitio pide usuario y contraseña**, el botón «Conectar con usuario y contraseña…» abre la ventana de Windows que los pide. Longhorn no los ve ni los guarda.
- En «Red» no se busca, no se borra ni se renombra: eso se hace ya dentro de una carpeta compartida.

### Personalizar carpetas

Clic derecho en una carpeta (o en varias a la vez) > «Personalizar carpeta…»: color, cuatro diseños (Vidrio, Clásica, Cristal y Anime), emblema y fotos en la portada, tuyas o las que hay adentro.

- El aspecto sigue a la carpeta al renombrarla, moverla o copiarla desde este explorador.
- «Mostrarla así también en el escritorio de Windows» crea un icono y lo anota en el `desktop.ini` de la carpeta. Al desmarcarla se quita y vuelve el que tenía. En las carpetas del escritorio viene marcada.

### Pilas

«Pilas» junta los archivos de la carpeta en montones por tipo, por fecha o por proyecto (la primera palabra del nombre). Clic en un montón lo abre en abanico; «Ver los…» muestra solo esos. Nada se mueve en el disco.

### Panorama

El botón «Panorama» muestra las fotos y videos de la carpeta en una pared curva, ordenados por fecha. Es nuestra versión de una idea del Longhorn original.

- Dos dedos en el trackpad (de lado o de arriba abajo), rueda del mouse, arrastrar el fondo o las flechas para recorrer. Abajo, la línea de tiempo salta a cualquier mes.
- Clic centra; Espacio da una vista previa; doble clic abre el visor.

### Franja de tareas

Arriba del contenido: cuántos elementos hay, tareas según lo que contiene la carpeta y filtros (Fotos, Videos, Música, Documentos). La flecha la oculta; vuelve con clic derecho en el fondo de la carpeta > «Mostrar u ocultar la franja de tareas».

Si la ocultas, vuelve con la flecha que aparece al lado de «Vidrio».

## Visor de fotos, videos y música

Se abre con doble clic en una imagen del Explorer. Para usarlo desde Windows: clic derecho en una foto > Abrir con > Elegir otra aplicación > `longhorn.exe`.

| Tecla o mouse | Hace |
|---|---|
| Flechas | Foto anterior y siguiente |
| Rueda, + y - | Acercar y alejar |
| 0, 1 | Ajustar a la ventana, tamaño real |
| Arrastrar | Mover la foto ampliada |
| R | Girar la vista (no cambia el archivo) |
| F5, F11 | Presentación, pantalla completa |
| Supr | Enviar a la papelera |

### Videos y música

Se reproducen en el visor y también en la vista previa (Espacio), con los códecs de Windows. La imagen la dibuja la tarjeta gráfica con Direct3D 11; si falla, el video sigue sin ella.

- Espacio pausa, ← → saltan 5 segundos, ↑ ↓ cambian el volumen, M silencia, F pantalla completa, Re Pág y Av Pág pasan de archivo.
- Hay velocidad (0,5× a 2×) y repetición. Las canciones siguen solas con la siguiente.
- Si a Windows le falta un códec, el visor lo dice y ofrece abrir con otro programa.

## Compilar

Con Rust y las herramientas de C++ de Visual Studio: `cargo build --release`

La primera vez descarga el código de rustyfiles (unos 180 MB) para tomar de ahí la pieza de comprimidos.

## Créditos

La bandeja y parte del escritorio están adaptadas de [Norbanner](https://github.com/NobodyNot543/Norbanner), licencia MIT.

Los comprimidos se leen y se extraen con `rf-archive`, la pieza de comprimidos de [rustyfiles](https://github.com/gelenmedya/rustyfiles), de Özer Güzel, licencia MIT. Los avisos en español de esa pieza vienen de las traducciones de rustyfiles.

Los textos de las licencias están en `CREDITOS.md`.
