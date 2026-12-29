# Longhorn Shell

Barra de tareas, menú Inicio, barra lateral y Explorer con estilo Longhorn para Windows 11 de 64 bits, en Rust.
No modifica archivos del sistema ni pide permisos de administrador.

- **Abrir:** ejecuta `longhorn.exe`.
- **Instalar:** abre `longhorn.exe` y elige «Instalar». Queda en `%LOCALAPPDATA%\Programs\Longhorn`, en el menú Inicio y en Configuración > Aplicaciones, desde donde se quita. No pide permisos de administrador. «Solo probar» lo usa desde donde está.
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

Inicio > «Configuración», o clic derecho en la barra. Lo de Longhorn (diseño, color, barra lateral, efectos, Tsuno), el volumen y el brillo se cambian ahí mismo. Lo de Windows (Wi-Fi, cuentas, privacidad, actualizaciones…) abre su página oficial. Se puede escribir para buscar. La de Windows sigue en «Abrir la de Windows» y con Win+I.

«Pintar los títulos de los programas» colorea la barra de título de los programas que usan la normal de Windows. Los que dibujan la suya, como los navegadores, no cambian.

### Estilos

Configuración > «Estilos», o clic derecho en la barra > «Editor de estilos…». Una maqueta del escritorio muestra el resultado al instante; se toca una parte para editarla: barra, Inicio, barra lateral, Explorador, Configuración, paneles, conversación, y fotos y videos.

- Cada parte puede llevar su propio diseño (Longhorn o Colina), color, transparencia, esquinas y letra. Lo que no se cambia se hereda de «Todo».
- «Estilos listos» pone uno hecho de una vez: Luna, Oliva y Plateado, los tres de XP, o el vidrio de Longhorn.
- «Deshacer» (o Ctrl+Z) vuelve paso a paso, y «Restablecer» deja la parte como «Todo». Los estilos se guardan con nombre.

### Aspecto de Windows

La ventana de Configuración de Windows 11 es de Microsoft y no se puede rediseñar por dentro sin tocar archivos del sistema. Longhorn le cambia lo que acepta desde afuera: transparencia, color del borde y esquinas; al salir la deja como estaba. El modo claro u oscuro y el color de énfasis sí la tiñen por dentro, y valen para todo Windows: se conservan al salir y «Volver a los colores que tenía Windows» los devuelve. Win+I puede abrir la Configuración de Longhorn si lo activas en «Escritorio y barra».

## Buscador de Inicio

Abre Inicio y escribe:

- **Un programa:** acepta iniciales y letras salteadas (`vsc`, `wrd`) y no importan las tildes.
- **Una cuenta:** `15000+19%`, `(3,5+2)*4`, `2^10`. Enter copia el resultado.
- **`>` y una orden:** bloquear, suspender, captura, papelera, widgets, modo juego y otras. Con `>` solo se ven todas.

## Anclar a la barra

- **Programa abierto:** clic derecho en su botón > «Anclar a la barra».
- **Desde Inicio, el escritorio o el Explorer:** clic derecho > «Anclar a la barra», o arrastra el archivo, programa o carpeta hasta la barra.
- **Ordenar:** arrastra los botones. **Quitar:** clic derecho > «Desanclar de la barra».
- La primera vez se traen los programas que tenías anclados en Windows. Los de la Tienda hay que anclarlos de nuevo.

## Movimiento y sonidos

Clic derecho en la barra > «Movimiento y sonidos…». Cada cosa se enciende y apaga por separado:

- **Fondo Aurora vivo:** cintas de luz que cambian con la hora y con el volumen de lo que suena. Se detiene en modo juego, con batería y cuando un programa lo tapa entero. Viene apagado porque reemplaza a tu fondo; al elegir una imagen se apaga solo. Va en el monitor principal.
- **Miniaturas en vivo:** pasa el mouse por un botón de la barra. Clic la abre, la X la cierra.
- **Reflejos y animaciones:** el brillo que sigue al mouse, Inicio saliendo de la barra y los destellos. También se apagan si desactivas las animaciones en Windows.
- **Ventanas en 3D:** Win+Tab recorre y al soltar la tecla Windows elige. Desde Inicio, «Ventanas en 3D» la deja abierta: rueda o flechas, Enter o clic. Son retratos de cada ventana, no video.
- **Tsuno paseando:** camina sobre la barra, se sienta en el borde de las ventanas, baila con la música y se duerme si no estás. Se la puede tomar y soltar donde sea; clic derecho para guardarla.
- **Sonidos:** originales, calculados por el programa.
- **Animación al iniciar:** un clic la salta.

## Tsuno

Tiene energía, ánimo y cariño, y se guardan entre un día y otro. No se enferma ni reclama si no estás.

- **Mimos:** pásale el mouse por la cabeza de lado a lado. Un clic la saluda.
- **Clic derecho:** conversar, darle una empanada, jugar a la pelota (la pelota también se toma y se lanza), ver cómo está.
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

Clic derecho en la barra > «Modo anime», o en el panel rápido. Pone el tema Sakura, el fondo ilustrado, los pétalos y a Tsuno en la barra lateral. Al apagarlo vuelven tu color y tu fondo. Tsuno y el fondo son dibujos originales de este proyecto (`arte/`).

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

- **Panel rápido:** clic en el parlante de la barra. Volumen, brillo, música, modo juego e historial del portapapeles (se guarda solo en memoria, salvo lo que fijes con el pin).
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
| Ctrl+T, Ctrl+W, Ctrl+Tab | Abrir, cerrar y cambiar de pestaña |
| Clic con la rueda | Abrir carpeta en pestaña nueva |
| F3, Tab | Dos paneles, pasar de uno a otro |
| F2 | Renombrar; con varios elegidos, en lote |
| Ctrl+Z | Deshacer el último renombrado |
| Ctrl+Shift+N | Nueva carpeta |
| Ctrl+H | Mostrar archivos ocultos |
| Supr, Shift+Supr | Papelera, borrar para siempre |

Los .zip se abren como carpetas (solo lectura; «Extraer todo» los descomprime al lado). El botón «Vidrio» cambia la transparencia.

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

## Créditos

La bandeja y parte del escritorio están adaptadas de [Norbanner](https://github.com/NobodyNot543/Norbanner), licencia MIT. El texto de la licencia está en `CREDITOS.md`.
