# Tapete

[English](README.md) · **Español**

### Un lugar para cada jugador.

*Porque lo mejor de Magic es jugar juntos.*

**Prepara, prueba y juega tus decks de Magic. Gratis, sin cuentas, en tu ordenador y en tu móvil.**

[**Descargar Tapete**](https://tapete.zodhub.app/es) · [Releases](https://github.com/PoolFlamingo/tapete/releases) · [Wiki](https://github.com/PoolFlamingo/tapete/wiki)

Tapete es una app gratuita para jugadores de *Magic: The Gathering*. Pegas tu
lista (de Moxfield, Archidekt, Arena o MTGO) y tienes el deck con sus cartas,
estadísticas y precio. Lo pruebas en solitario contra un rival fantasma que
contrarresta tus hechizos, quita tus criaturas y barre el campo, o juegas con tus
amigos a distancia con un código o un enlace, hasta diez jugadores, sin cuentas ni
webcam. Cada partida queda guardada y se puede repetir. Y si quieres probar el
deck en una mesa de verdad antes de comprarlo, saca un PDF listo para imprimir.

Funciona en Linux, Windows, macOS y Android, en 15 idiomas, sin anuncios. Tus
decks se quedan en tu equipo.

> Tapete se llamó *Proxy Builder* hasta la versión 3.6. Tus decks, partidas e
> identidad siguen igual.

![Tapete con un deck cargado](docs/screenshots/main-view.jpg)

<!-- Vídeo de presentación: sustituir esta línea por el enlace o el reproductor. -->

---

## Jugar con tu deck

La pestaña **Jugar** pone tu deck en una mesa virtual para probarlo y jugarlo,
en solitario o con amigos, con las mismas imágenes que imprimirías (proxies
diseñadas incluidas):

- **Partidas en solitario** con la mano inicial y la regla de mulligan que
  elijas (Londres, Londres con el primero gratis, amistoso o libre), turnos,
  vidas, venenos, daño de comandante y contadores de jugador.
- **Todo con el ratón o el teclado:** arrastra cartas entre la mano, el campo y
  las zonas; el menú de cada carta la gira, la transforma, le pone contadores,
  le cambia la fuerza y la resistencia, la adjunta, señala objetivos o la manda
  a cualquier sitio; y cada acción tiene su atajo (la lista, a un clic).
- **Lo que hace falta con la biblioteca:** robar, moler, escrutar, vigilar,
  mirar las de arriba o abajo, buscar (con filtros por tipo y color), revelar
  hasta (cascada, descubrir…), fichas (las del deck, rápidas como Tesoro o
  Comida, cualquiera de Scryfall o una libre), dados y monedas.
- **La vista grande** de la carta bajo el ratón, con un panel de estado que
  explica cada contador y cada bono.
- **Deshacer todo lo que quieras**, y un registro de la partida escrito en tu
  idioma.
- **Decks con más cartas de las que se juegan** (variantes de diseño,
  alternativas para probar otras sinergias): guarda **listas para jugar** con
  el comandante (la variante de diseño que quieras) y 99 más, comprobadas
  (tamaño, repetidas e identidad de color). El deck no cambia.
- **Tu tapete**: una imagen tuya o la ilustración de una carta, por deck, con
  un velo oscuro y desenfoque para que las cartas destaquen.
- **No pierde ninguna partida:** se guarda mientras juegas y «Jugar» ofrece
  seguirla al volver a abrir la app.

![Una partida en marcha](docs/screenshots/table.jpg)

### Sparring, dados y monedas

- **Sparring:** en solitario puedes activar un rival fantasma que de vez en
  cuando responde a tus jugadas, como lo haría una mesa de verdad: contrarresta
  un hechizo, quita una criatura que acaba de entrar, barre el campo después de
  un ataque. Tú eliges lo fuerte que juega y decides si cada respuesta ocurre.
- **Más fantasmas:** añade hasta nueve, cada uno con su propia vida, para sentir una
  mesa de varios jugando en solitario. No traen más respuestas; el Sparring es el mismo.
- **Dados y monedas** en 3D de verdad, con física (o un 3D más ligero o un 2D
  plano, en Ajustes), con tus colores, tu acabado o tu propia imagen. El
  resultado se decide antes de la animación, así que siempre es justo.

### Con otros jugadores

- **Hasta 10 jugadores** en un mismo equipo («Partida local»: cada uno juega
  su turno en la misma pantalla) o **en red**. La mesa puede enseñar un solo
  tablero, uno grande y el resto en miniatura, dos a la vez o una rejilla.
- **En red sin cuentas:** crea una partida y manda el código o el enlace
  (`https://tapete.zodhub.app/join/…`, que abre la app o lleva a descargarla);
  tus amigos entran con su propio deck, o solo a mirar. La conexión va directa
  entre los equipos y solo usa un relé cuando no hay camino directo. El enlace
  nunca lleva tu dirección IP.
- **Amigos y mensajes (opcional):** añade amigos con un código, un enlace o un
  QR, escríbeles e invítalos a tu partida con un toque. Los mensajes van
  cifrados de punta a punta: el servidor de Tapete solo los pasa y no puede
  leerlos. Nada de esto se manda hasta que lo aceptas en «Amigos», y puedes dejarlo
  y pedir que se borre todo del servidor cuando quieras.
- **Formatos:** Commander (daño e impuesto de comandante), 60 cartas, Limitado
  o libre; equipos con vida compartida o no, Dos Cabezas, Archienemigo y
  Planechase; al mejor de 1, 3 o 5. En la mesa no hay banquillo: se juega la lista y,
  si la partida lo permite, entre partida y partida cada jugador puede cambiar de mazo
  o de lista (a los demás se les avisa).
- **Las manos son privadas:** siempre ves cuántas cartas tienen los demás,
  con su reverso (el del deck, también en las de doble cara). Los compañeros
  de equipo se ven la mano, salvo que lo desactives.
- **Chat, avisos rápidos** («Espera», «Respondo», «OK»…) y señales de
  prioridad, con un bocadillo en el tablero de cada jugador, y sonidos de mesa.

![Cuatro tableros en rejilla](docs/screenshots/table-grid.jpg)

![El chat y los avisos rápidos](docs/screenshots/table-chat.jpg)

### Después de la partida

- Un **resumen** con quién ganó y cómo, el puesto de cada jugador, las rondas
  y la duración.
- La **repetición** de la partida entera: ve a cualquier momento, reprodúcela
  a la velocidad que quieras y mírala como cualquier jugador.
- El **historial** de todas tus partidas, con el deck y la lista para jugar de
  cada asiento, filtros por resultado y formato, y lo de cada deck en sus
  propiedades.

---

## De la lista al deck en un minuto

1. **Pega la lista** como la tengas: `4 Lightning Bolt`, `1 Sol Ring (CMM) 410`…
   Vale el formato de Moxfield, Arena o MTGO, y la lista copiada como texto de
   Archidekt (con su cabecera `SIDEBOARD` o `#SIDEBOARD`). También se puede
   importar un deck de Archidekt por su URL, con banquillo o sin él.
2. **Pulsa «Cargar lista».** La app busca cada carta, elige la impresión,
   descarga las imágenes y, si quieres, añade sola las fichas que crea el deck.
3. **Revisa las hojas.** Lo que ves es lo que se imprime: la vista previa y el
   PDF salen del mismo cálculo, al milímetro.
4. **Exporta el PDF.** Imprime al 100 %, recorta y a jugar.

![Las hojas del deck, tal cual saldrán en papel](docs/screenshots/sheets.jpg)

---

## Tu biblioteca de decks

Todos tus decks en un sitio, con su portada. Se **guardan solos** mientras
trabajas. Puedes duplicarlos, renombrarlos y **exportarlos como `.tapdeck`** con
todas sus imágenes dentro para pasarlos a otro equipo o a un amigo. «Liberar
espacio» borra las imágenes que ya no usa ningún deck.

- **Etiquetas tuyas**, con nombre y color: Commander, Por imprimir, Viernes de
  juego… Se ponen a un deck o a varios a la vez, y se filtra por una o por
  varias (los que tengan alguna o los que tengan todas).
- **Favoritos** arriba, **notas** en cada deck y la **portada** que elijas
  entre sus cartas.
- **Búsqueda** por el nombre del deck, por las cartas que lleva, por sus notas o
  por sus etiquetas. **Filtros** por identidad de color (los incluye, exactos o
  como mucho), por clase (Commander, construido, limitado), por los formatos en
  los que es legal, por el idioma de sus cartas y por si lleva cartas diseñadas
  o imágenes propias.
  Si un deck está de verdad en otro idioma pero sus cartas están vinculadas a
  impresiones en inglés, se le pone el **idioma a mano** desde su menú; de una
  imagen propia también se puede decir en qué idioma está.
- **Orden** por fecha de modificado, abierto o creado, nombre, cartas, precio,
  coste medio o colores, y **grupos** por etiqueta, colores, clase o idioma.
  Agrupados por etiqueta, un deck con varias sale en cada una.
- Dos vistas: la **cuadrícula**, en tres tamaños, y la **lista**, con los datos
  técnicos de cada deck: colores, clase y bracket, cartas y fichas, coste
  medio, precio estimado, idioma, imágenes propias y fechas.
- Varios decks a la vez (Ctrl + clic, Mayús + clic, Ctrl + A) para etiquetarlos,
  marcarlos como favoritos o borrarlos juntos.

![La biblioteca](docs/screenshots/library.jpg)

![La biblioteca en lista, agrupada por etiqueta](docs/screenshots/library-list.jpg)

---

## Estadísticas del deck

Un panel completo con datos y precios de Scryfall:

- **Resumen**: cartas, tierras recomendadas, coste medio, precio estimado y
  probabilidad de una buena mano inicial.
- **Curva de maná** por tipo, colores, identidad de color y fichas que usa el
  deck.
- **Funciones**: rampa, robo, eliminación, barridos, contrahechizos, tutores,
  fichas… deducidas del texto de reglas de cada carta, con un botón para
  seleccionarlas en el deck.
- **Probabilidades**: calculadora de robo (hipergeométrica), tierras en la mano
  inicial y probabilidad de llegar a cada tierra por turno, empezando tú o el
  rival.
- **Precios** en euros (Cardmarket) o dólares (TCGplayer) de la impresión
  elegida, por tipo y de la más cara a la más barata.
- **Bracket de Commander**: en cuál está el deck y por qué, sus combos de dos
  cartas (de [Commander Spellbook](https://commanderspellbook.com)), qué cartas
  quitar para jugar en uno más bajo, su potencia sobre 10 y en qué turno ganaría.
- **Legalidad** por formato. El formato se detecta solo o se elige a mano.

![Resumen de estadísticas](docs/screenshots/stats-summary.jpg)

![Calculadora de probabilidades](docs/screenshots/stats-odds.jpg)

![Funciones de cada carta](docs/screenshots/stats-roles.jpg)

![Precios del deck](docs/screenshots/stats-prices.jpg)

---

## Consulta cualquier carta

La pestaña **Buscar** encuentra cualquier carta de Magic sin deck de por medio: por
nombre en cualquier idioma, con la sintaxis de Scryfall o con filtros (colores e
identidad de color, tipo, rareza, formato, coste de maná, set, idioma), en el orden
que quieras. Abre una carta para leer su texto, sus aclaraciones de reglas, su
legalidad, su precio en euros y dólares y sus otras impresiones, y añádela al deck
abierto si quieres.

---

## A tu gusto

La interfaz en **15 idiomas**: inglés, español, francés, alemán, italiano,
portugués de Brasil, rumano, polaco, neerlandés, ruso, ucraniano, japonés,
coreano y chino simplificado y tradicional, elegidos en una lista con la
bandera de cada uno. Las traducciones están hechas con cuidado pero sin
revisión nativa: las correcciones son bienvenidas como issues en GitHub. Tema
claro u oscuro, más de cuarenta temas de color, tres estilos de superficie
(plano, relieve y cristal), materiales, efectos y tamaño de la interfaz. «Más temas…» instala cualquier tema de la comunidad de
[tweakcn](https://tweakcn.com/community) por su enlace, con sus letras.

Al cerrar la ventana, Tapete se queda en la bandeja del sistema, con el icono en
el color del tema y un menú que lo abre en cualquiera de sus pestañas; se puede
desactivar en Ajustes.

![Ajustes](docs/screenshots/settings.jpg)

---

## Todo Scryfall a mano

**Cambiar de impresión.** Cada carta tiene todas sus ediciones a un clic, en
cualquier idioma, con opción de ver solo las de alta resolución. Puedes cambiar
una sola copia o todas a la vez.

![Elegir la impresión de una carta](docs/screenshots/variants.jpg)

**Buscar y añadir cartas** por nombre (con autocompletado) o con la sintaxis de
Scryfall: `t:dragon c:r r:m` saca los dragones rojos míticos. Doble clic y
entra en el deck.

![Buscar con la sintaxis de Scryfall](docs/screenshots/add-card.jpg)

**Explorar sets enteros**, con todas sus cartas, y cargar las que elijas (o el
set completo) para sustituir la lista o añadirlas al final.

![El explorador de sets](docs/screenshots/browse-sets.jpg)

Y además:

- **Idioma de las cartas.** Elige en qué idioma quieres las impresiones; si una
  carta no existe en ese idioma, se queda en inglés y te avisa. «Reaplicar
  idioma» cambia de golpe todas las que no estén fijadas.
- **Fichas automáticas.** Las fichas, emblemas y copias que crean tus cartas se
  añaden solas al final. «Detectar fichas» busca las que le faltan a un deck ya
  hecho, también por las cartas propias vinculadas.
- **Más allá de Scryfall.** Las fichas que Scryfall no tiene (como Kelp o
  algunos Ooze) salen del catálogo de fichas de Cockatrice, en la lista, en
  «Añadir carta» y al vincular. También se encuentran las cartas escritas por
  su nombre en otro idioma que Scryfall no tiene impresas así; en *Ajustes* se
  puede descargar un índice de nombres en todos los idiomas para hacerlo sin
  preguntar en línea.
- **Imágenes nítidas en tu idioma.** Cuando Scryfall solo tiene un escaneo
  borroso de una carta, la imagen nítida de la misma impresión sale de Gatherer,
  el catálogo de Wizards. Los mazos que ya tenías mejoran con un botón.
- **Decks experimentales**, para cartas que aún no han salido: di qué carta es
  una imagen (coste, tipo, texto, fuerza y resistencia), pega el texto de un
  spoiler o deja que la app lea la foto, o crea una carta desde cero. Cuenta en
  las estadísticas, tiene su propia proxy y, si la partida lo permite, se juega.
  Cuando salga, la vinculas con la de verdad.
- **Avisos honestos**: carta no encontrada, imagen de baja resolución, carta que
  Scryfall aún no tiene escaneada… Cada casilla lo marca.

---

## Editor de cartas

La pestaña **Diseñar** y la opción «Diseñar proxy» del menú de cada carta
sirven para crear tu propia versión de una carta, con marco nuevo y los textos
traducidos:

- **Textos en cualquiera de los 15 idiomas** sacados de la impresión de la
  carta real en ese idioma (nombre, línea de tipo y reglas), elegido por
  deck; el inglés, siempre a un clic. El rumano, el polaco, el neerlandés y el
  ucraniano no tienen cartas impresas: sus reglas salen en inglés y la línea
  de tipo, traducida. Las letras del japonés, el coreano y el chino se bajan la
  primera vez que se elige uno de esos idiomas. Para las cartas sin impresión
  en el idioma elegido hay una traducción sugerida a partir de frases
  oficiales.
- **Arte** de Scryfall, subido, pegado o recortado de otra carta, con zoom,
  encuadre y giro.
- **Marcos y estilos** de un pack de marcos, con color, corona de legendaria
  y caja de reglas automáticos o a mano. Además del pack de la casa están los
  **marcos originales** de imagen (los M15 de Card Conjurer, normal y
  despejado), que se descargan la primera vez que se eligen. La caja de
  reglas puede ajustar su altura al texto (los tokens con poco texto quedan
  más despejados) o quedarse fija, en cualquier marco.
- **Letras libres** para descargar desde la app: de aire clásico, medieval o
  de fantasía para el título (Cinzel, Almendra, Uncial Antiqua, Grenze
  Gotisch…) y muy legibles para las reglas, además de una pixelada (Pixelify
  Sans). La colección decide cuánto se estrechan el título y el tipo, siempre
  y como mucho.
- **Packs de marcos para descargar.** El primero es **Balatro**: marcos de
  pixel art en siete estilos (Joker, Planeswalker, Espectral, Tarot, Planeta,
  Vale y Tierra), con sus fichas de maná, etiquetas de rareza y palabras de
  colores, y reversos, fichas y tierras ya hechos para añadir al deck.
- **Colecciones** con su símbolo y numeración, para que todo el deck parezca de
  la misma edición.
- Casi todas las maquetaciones de Magic: planeswalkers, sagas, clases, casos,
  niveles, aventuras, cartas partidas, flip, doble cara, batallas, meld,
  mazmorras y cartas grandes.
- **Diseñar el deck** entero de una vez (un borrador por carta, que luego se
  revisa) y **exportar imágenes** PNG a 300, 600 o 900 PPP, en carpetas `es/` y
  `en/`.

Las cartas diseñadas se imprimen en el PDF desde el diseño, a la resolución de
exportación.

![El editor de cartas](docs/screenshots/card-editor.jpg)

![La misma carta en inglés](docs/screenshots/editor-in-english.jpg)

---

## Retoca cada carta

Giro, zoom, encuadre y **once ajustes de imagen**: brillo, exposición,
contraste, saturación, calidez, intensidad, nitidez, claridad, reducción de
ruido, viñeta y desvanecido. La vista se actualiza al instante y lo que ves es
el mismo render que irá al PDF.

![Editar una carta](docs/screenshots/edit-card.jpg)

Cuando termines, decide a qué llega el cambio:

- **Aplicar**: solo a esta carta.
- **Aplicar también a sus copias**: a todas las que llevan la misma imagen, con
  giro, encuadre y retoques. Perfecto para las cuatro copias de una carta o
  para todas las tierras básicas del mismo arte.
- **Aplicar a todas las cartas**: los retoques de color a todo el deck (el giro
  y el encuadre se quedan en la carta).

![Las cuatro Islas retocadas de una vez](docs/screenshots/retouched-copies.jpg)

---

## Tus propias imágenes

- **Sube cartas propias** (alters, cartas hechas por ti, escaneos) o
  **arrástralas** a la vista previa: sobre una carta la reemplazan y fuera se
  añaden.
- **Reverso a tu gusto**: uno para todo el deck o uno distinto por carta.

### Vincular tus proxies con su carta real

Una imagen propia es solo una imagen: la app no sabe qué carta es. Al
vincularla con su carta de Scryfall, la imagen no cambia, pero la carta pasa a
contar en las estadísticas, en los precios y en la legalidad, y la info de
carta muestra su nombre y edición reales.

Aquí, un deck de proxies en español recién subido. Cada carta se llama como su
fichero y nada más:

![Proxies propios sin vincular](docs/screenshots/link-before.jpg)

Para reconocerlas, la app lee cada imagen con **OCR**: el título, la línea de
tipo y el pie, donde muchos proxies llevan el nombre original. Busca lo leído
en el catálogo de Scryfall, en cualquier idioma, y propone la carta con un
grado de confianza: exacta, probable o sin propuesta. El nombre original se
encuentra esté donde esté (junto al artista, en una esquina, en la caja de
reglas), y también se leen la edición, el número y el idioma del pie, así que
queda apuntado el idioma de la imagen. La lectura se hace en tu equipo.

Se puede vincular de tres maneras:

**Una carta.** Clic derecho → «Vincular con una carta…». La búsqueda empieza
con el nombre del fichero y «Detectar con OCR» lee la carta. Aquí acierta
hasta la edición exacta.

![Vincular una carta con OCR](docs/screenshots/link-one.jpg)

**Las seleccionadas.** Selecciona varias con Ctrl o Mayús y, con el clic
derecho, «Vincular las seleccionadas…». El diálogo deja elegir
entre la selección y todo el deck, y entre leer solo las que faltan o todas
otra vez.

![Vincular las seleccionadas desde el menú](docs/screenshots/link-selection-menu.jpg)

![Solo las seleccionadas](docs/screenshots/link-selection.jpg)

![Propuestas para las seleccionadas](docs/screenshots/link-selection-result.jpg)

**Todo el deck.** El botón «Vincular con una carta» del panel izquierdo lee de
una vez todas las imágenes propias del deck, con barra de progreso y tiempo
restante, y se puede parar a medias para revisar lo leído. Cada propuesta se
puede cambiar en su desplegable o desmarcar antes de pulsar «Vincular». En este
deck también reconoce un proxy con arte inventado (Rimuru) por el nombre
original de su pie: Jodah, Archmage Eternal.

![Vincular todo el deck de una vez](docs/screenshots/link-whole-deck.jpg)

El resultado: las mismas imágenes, ahora con su carta real detrás.

![Proxies vinculados](docs/screenshots/link-after.jpg)

---

## Las hojas, como en una mesa de trabajo

![Menú de cada carta](docs/screenshots/card-menu.jpg)

- **Arrastra** las cartas para reordenarlas, o usa «Mover antes / después / a
  la posición…». Selecciona varias con Ctrl o Mayús y actúa sobre todas.
- **Fija** una carta en su casilla para que nada la mueva.
- **Marca** una carta como **variante de diseño** (otra versión de una carta que
  ya está, para escoger una después), **opcional** o **banquillo**. Las marcadas
  se imprimen, pero no cuentan para el tamaño del mazo, el límite de copias ni
  las estadísticas: un Commander con variantes sigue sumando 100. Las de la
  sección Sideboard de la lista llegan ya marcadas.
- **Auto ordenar** junta las copias, quita los huecos y respeta las fijadas.
- **Info de carta** muestra el nombre y la edición de cada casilla; **Ver
  reversos** enseña la otra cara de la hoja.
- **Deshacer y rehacer** con Ctrl+Z y Ctrl+Mayús+Z (los últimos cien cambios).
- **Zoom** con Ctrl + rueda, y las hojas que no están a la vista no gastan
  memoria: decks de cientos de cartas se mueven con soltura.

![Nombre y edición de cada carta](docs/screenshots/card-info.jpg)

---

## Un PDF hecho para imprenta casera

![Una hoja del PDF exportado, con guías de corte](docs/screenshots/pdf-result.jpg)

- **Calidad** a 300, 600 o 900 PPP, en JPEG (con calidad ajustable) o PNG.
- **Papeles**: A3, A4, A5, Letter, Legal, Tabloid y papel de foto (4×6″,
  5×7″, 8×10″, 8×12″), en vertical o apaisado.
- **Tamaño de carta** estándar de Magic (63 × 88 mm) o póquer
  (63,5 × 88,9 mm), con margen mínimo y separación entre cartas.
- **Sangrado** para que no quede filo blanco al cortar, repitiendo el borde o
  en espejo, también en los reversos.
- **Guías de corte** con el color, grosor y longitud que quieras.
- **Oscurecer bordes** claros de escaneos viejos (por contraste, negro sólido o
  umbral), sin tocar las cartas de borde blanco o arte completo.
- **Doble cara**: una cara o dúplex (los reversos salen siempre derechos,
  reflejados de izquierda a derecha, nunca girados).
  - La **hoja de calibración** dúplex y **«Alinear filas»** corrigen el
    desplazamiento de tu impresora fila a fila, midiendo con una regla.
- **Partir el PDF** cada N hojas.
  - Si el fichero va a ser enorme, la app avisa antes y propone bajar la
    calidad.
- **Presets**: guarda todos los ajustes de impresión con un nombre («Brother
  HL-L2350») y úsalos en cualquier deck.
- La exportación va con barra de progreso y se puede cancelar en cualquier
  momento.
- Los **⋮** junto a «Exportar PDF» copian la lista del deck para Moxfield,
  Arena, MTGO o en texto plano, la descargan para MTGO o guardan el deck con sus
  imágenes (`.tapdeck`).

![Exportando](docs/screenshots/exporting.jpg)

### El sello de Tapete

Todo lo que Tapete imprime o exporta lleva el sello «Tapete · No a la venta», en el
idioma de la carta, centrado bajo los créditos del artista y del copyright (sobre
fondo liso, en blanco o negro según el contraste; sobre uno cargado, en una
pastilla oscura semitransparente). En el PDF es texto vectorial encima de la
imagen, y cada hoja lleva una línea en el margen. También sale en la vista previa
de las hojas, al guardar una carta como imagen y en los PNG de tus diseños. No se
puede apagar, y nunca se pinta en la mesa ni en el editor.

En el panel de exportar («Sello de Tapete») eliges cómo se ve: el tamaño (80–150 %),
el grosor normal o fino, la pastilla oscura siempre y dónde va: automático (como
arriba) o fijo en un borde, arriba o abajo, o en vertical en cualquiera de los
laterales. Nunca se mueve hacia el centro de la carta. Lo que eliges se guarda con
el mazo y con sus presets.

### Cartas de doble cara y cartas grandes

Las cartas de doble cara se imprimen con su reverso real en dúplex o, si tu
impresora es de una cara, como **pares intercalados**: las dos caras en
casillas seguidas, listas para meter en la misma funda. Las cartas grandes
(planos, planes, Vanguard) van en hojas propias al final, a su medida.

![Pares de doble cara intercalados y guías de corte](docs/screenshots/dfc-pairs-and-guides.jpg)

---

## Por dentro

- **Aplicación nativa** hecha con Tauri y Rust: todo lo pesado (búsquedas,
  descargas, imágenes, PDF, estadísticas) va en Rust y aprovecha todos los
  núcleos.
- **Local y privada.** Tus decks y tus imágenes se quedan en tu equipo. Se
  conecta a Scryfall para cartas, imágenes y precios (lo ya descargado queda
  en caché), y a los demás jugadores solo cuando juegas en red.
- **Exacta al milímetro.** La vista previa y el PDF usan la misma geometría,
  así que lo que ves en pantalla es lo que sale de la impresora.

---

## Descargar

Los instaladores de cada versión están en la página de *Releases* del
repositorio. No van firmados: en Windows (SmartScreen) puede salir la pantalla azul
«Windows protegió su PC» (Más información → Ejecutar de todas formas) y macOS (Gatekeeper)
pedirá abrir la app con clic derecho → Abrir la primera vez. En Windows, recién
instalada, se actualiza sola a la última versión la primera vez que se abre.

Si Windows 11 dice que ha bloqueado Tapete y **no te da ningún botón para abrirla**, es el
**Control inteligente de aplicaciones**, no SmartScreen. Bloquea los programas sin firma que Microsoft
todavía no conoce, también si ya están instalados; no quiere decir que haya encontrado un virus. Windows
no permite una excepción para un solo programa: la única forma de abrir Tapete ahí es desactivarlo en
*Seguridad de Windows → Control de aplicaciones y navegador → Control inteligente de aplicaciones*. Eso
quita esa protección a todos los programas, así que piénsalo; el antivirus de Windows sigue funcionando. Con
Windows al día se puede volver a activar, pero entonces volverá a bloquear Tapete. Si prefieres no tocarlo,
tienes Tapete para Android y para Linux.

Desde ahí la app se actualiza sola: al abrirla (y cada pocas horas) busca una
versión nueva, la baja sin molestar y ofrece reiniciar. Se puede apagar, o
buscar a mano, en Ajustes → Actualizaciones. Cada actualización va firmada y la
app la comprueba antes de instalarla; en Linux, el `.deb` y el `.rpm` piden tu
contraseña para instalarla. Las versiones anteriores a la 2.4.0 aún no lo
tienen: instala la 2.4.0 a mano una vez.

Los datos viven en la carpeta de datos de la app (`com.estigio.proxybuilder`):
la biblioteca (`library.db`), las imágenes de los decks (`blobs/`) y el
registro (`logs/tapete.log`). La caché de miniaturas se puede borrar
desde la app sin perder nada.

### Android

La misma app, con la disposición adaptada al dedo: una pantalla a la vez en el
móvil (pestañas abajo, hojas y diálogos a pantalla completa) y los paneles de
siempre en la tableta. Los gestos táctiles sustituyen al clic derecho y al ratón
encima: pulsación larga para los menús, un toque para leer una carta, dos dedos
para el zoom. El editor de cartas es reducido en el móvil (textos, ilustración,
marco y colores) y completo en la tableta. La mesa de juego se juega con un
tablero a la vez, en horizontal.

| Deck | Editor de cartas | Biblioteca | Ajustes |
|---|---|---|---|
| ![Las hojas en el móvil](docs/screenshots/mobile/sheets.jpg) | ![El editor en el móvil](docs/screenshots/mobile/design.jpg) | ![La biblioteca en el móvil](docs/screenshots/mobile/library.jpg) | ![Los ajustes en el móvil](docs/screenshots/mobile/settings.jpg) |

![La mesa de juego en el móvil, en horizontal](docs/screenshots/mobile/table.jpg)

Móviles y tabletas con Android 8 o superior y procesador ARM de 64 bits (casi
todos los de los últimos años). No hay versión en la Play Store: el APK se
instala desde la página de *Releases*.

1. Baja `Tapete_<versión>_android-arm64.apk` de la última release,
   directamente desde el navegador del aparato o desde un ordenador (y cópialo).
2. Android solo instala apps de «orígenes desconocidos» si lo permites. La primera
   vez te pedirá permitirlo a la app con la que abriste el fichero (el navegador
   o el gestor de archivos): permítelo **solo a esa app** (Ajustes → Apps →
   Acceso especial → Instalar apps desconocidas) y, si quieres, vuelve a
   quitárselo después.
3. Abre el fichero bajado y pulsa *Instalar*.

Desde ahí la app se actualiza por dentro: busca como la de escritorio (Ajustes →
Actualizaciones), baja el APK nuevo, comprueba su firma y abre el instalador de
Android, que te pide confirmar. La primera vez Android pedirá también permitir
a la propia Tapete instalar apps (te abre ese ajuste). Si algo falla ahí,
*Bajar desde GitHub* abre la página de Releases. Todos los APK van firmados con
la misma clave, así que las actualizaciones se instalan encima de la versión
anterior y conservan tu biblioteca; un APK firmado con otra clave (por ejemplo,
una versión de pruebas) no se puede instalar encima, y desinstalar antes borra la
biblioteca: exporta tus decks (`.tapdeck`) antes de probar uno.

---

## Apoyar Tapete

Tapete es gratis y no tiene anuncios, y va a seguir así. Si te sirve, hay
[varias formas de ayudar a que siga adelante](https://tapete.zodhub.app/es/support): contar lo que falla,
corregir una traducción, enseñársela a tu grupo o hacer una donación.

Las donaciones son solo para mantener el servidor y seguir mejorando la app. No desbloquean nada: todo el
mundo tiene la misma app.

Para saber cuánta gente la usa, la app avisa a su servidor al abrirse, con un código al azar que no es tu nombre
ni el de tu ordenador: el sistema, la versión, el tipo de instalador, el idioma y si usas Amigos; el servidor añade
el país. Se puede apagar en Ajustes > Acerca de, y entonces se borra del servidor.

---

## Para desarrollar

Tauri 2 + Rust + React/TypeScript.

### Requisitos

- Node 22 y pnpm 12 o superior.
- Rust estable (1.92 o superior).
- En Linux, las librerías de Tauri:
  `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

### Arrancar

```bash
pnpm install
pnpm tauri dev
```

La primera compilación de Rust tarda varios minutos.

### Comprobar

```bash
pnpm check            # TypeScript, tests, Biome, textos y Knip
pnpm check:clippy     # avisos de Rust (bloqueantes)
pnpm test:rust        # tests de Rust
```

### Instaladores

`pnpm tauri build` genera los de la plataforma en la que se ejecuta. El
workflow `.github/workflows/release.yml` genera los de Linux, Windows y macOS
(Intel y Apple Silicon) en un borrador de release. Para sacar una versión:
`pnpm release patch` (o `minor`, `major`, `X.Y.Z`; con `--dry` solo comprueba).
Sube la versión en los cuatro sitios, la commitea y la sube, espera a la CI,
lanza el workflow a mano (pestaña Actions → release) y, al terminar, pregunta si
publicar el borrador. Al publicarlo se crea la etiqueta. Necesita `gh` con la
sesión iniciada.

Los instaladores van firmados para el actualizador de la app (no para
SmartScreen ni Gatekeeper) con la clave del secreto `TAURI_SIGNING_PRIVATE_KEY`
del repositorio; su mitad pública está en `tauri.conf.json`. El borrador lleva
un `latest.json` con una entrada por instalador, y las apps instaladas lo ven al
publicarlo. Si se pierde la clave privada, las versiones instaladas no aceptarán
ninguna actualización nueva.

La release incluye también el APK de Android (solo arm64, el trabajo `android`
del mismo workflow, con el nombre `Tapete_<versión>_android-arm64.apk`).
Va firmado dos veces: con la clave de Android (secretos del repositorio
`ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` y `ANDROID_KEY_BASE64`, el `.jks` en
base64; en local, `src-tauri/gen/android/keystore.properties`, ignorado por git)
y, para el actualizador de la app, con la misma `TAURI_SIGNING_PRIVATE_KEY` (su
`.sig` va a su lado). El trabajo no toca `latest.json`, porque los de escritorio
lo reescriben en paralelo: `pnpm release` añade al final la entrada
`android-aarch64` (la URL del APK y el contenido del `.sig`). Si se pierde la
clave de Android, nadie podrá actualizar la app instalada sin desinstalarla, y
eso borra su biblioteca.

---

## Licencia

El código de Tapete es software libre con la
[Licencia Pública General de GNU v3.0 o posterior](LICENSE): puedes usarlo,
estudiarlo, compartirlo y modificarlo, y si distribuyes una versión modificada
tienes que publicar su código con la misma licencia.

La licencia cubre el código y los recursos propios de Tapete. Los recursos de
terceros conservan sus licencias (ver Créditos), y los nombres, textos, imágenes y
marcos de Magic: The Gathering son de Wizards of the Coast y no los cubre.

## Créditos

Los datos y las imágenes de las cartas vienen de [Scryfall](https://scryfall.com).
Los marcos originales del editor vienen de
[Card Conjurer](https://github.com/Investigamer/cardconjurer): la app los
descarga al usarlos y no los distribuye.
Las plantillas y las cartas de ejemplo originales del pack Balatro son de
**u/Poke_Hybrids** ([publicación original](https://www.reddit.com/r/mtg/comments/1fglapq/balatrothemed_mtg_proxy_deck/)):
PoolFlamingo las ha integrado en Tapete, pero no es su creador original, y la
autorización expresa para redistribuirlas dentro de Tapete está pendiente de
confirmación. La letra del pack es m6x11plus, de Daniel Linssen. Balatro es un
juego de LocalThunk. Las fichas que no están en Scryfall vienen de
[Cockatrice](https://github.com/Cockatrice/Magic-Token), los nombres en otros
idiomas de [MTGJSON](https://mtgjson.com) y
[magicthegathering.io](https://magicthegathering.io), los temas de color de
más de [tweakcn](https://tweakcn.com), los emoji y las banderas de
[Noto Color Emoji](https://github.com/googlefonts/noto-emoji) (OFL 1.1 y
Apache 2.0; las banderas, de dominio público) y las letras del japonés, el
coreano y el chino de Noto Sans CJK en [Google Fonts](https://fonts.google.com)
(OFL 1.1), y los sonidos de cartas y dados de la mesa de [Casino Audio](https://kenney.nl/assets/casino-audio)
de [Kenney](https://kenney.nl) (CC0).
El logo y el icono de la app (el icono «card-play») y los iconos de juego de la interfaz vienen de
[game-icons.net](https://game-icons.net) (CC BY 3.0).
Tapete es un proyecto de fans, gratuito y no oficial. No está afiliado, respaldado ni patrocinado por Wizards
of the Coast. Magic: The Gathering es una marca de Wizards of the Coast LLC. Los datos y las imágenes de las
cartas vienen de Scryfall.
