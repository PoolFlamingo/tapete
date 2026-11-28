import { markForTranslation } from "@/components/language-provider";
import type { View } from "@/stores/ui-store";
import type { BaseStep } from "./logic";

/**
 * Un paso del tutorial: la zona que se resalta (el elemento con ese
 * `data-tutorial`) y lo que se cuenta de ella. Sin `ancla`, o si la zona no
 * está en pantalla (Diseñar sin una carta elegida, o una zona que en móvil
 * está en otra pestaña), la tarjeta sale en el centro. Con `tactil` (ver
 * `PasoBase`) el paso cuenta lo mismo sin clic derecho, teclas ni ratón
 * encima cuando se toca con el dedo.
 */
export type Step = BaseStep;

export const STEPS: Record<View, Step[]> = {
	deck: [
		{
			titulo: markForTranslation("Te damos la bienvenida a Tapete"),
			texto: markForTranslation(
				"Monta un deck de Magic con imágenes de Scryfall o tuyas, diseña tus propias proxies y sácalas en un PDF listo para imprimir. Este recorrido enseña qué hay en cada zona; puedes repetirlo cuando quieras con el botón de ayuda de arriba.",
			),
		},
		{
			ancla: "pestanas",
			titulo: markForTranslation("Cinco pantallas"),
			texto: markForTranslation(
				"Deck: la lista, las hojas y la exportación. Diseñar: el editor de cartas, para hacer tus propias proxies. Biblioteca: todos tus decks guardados. Buscar: consulta cualquier carta. Jugar: la mesa, para jugar un deck en solitario o con más gente.",
			),
		},
		{
			ancla: "nombre-deck",
			titulo: markForTranslation("El nombre del deck"),
			texto: markForTranslation(
				"Haz clic para cambiarlo. El deck se guarda solo mientras trabajas: a la derecha verás cuándo está guardado.",
			),
		},
		{
			ancla: "lista-cuadro",
			titulo: markForTranslation("La lista de cartas"),
			texto: markForTranslation(
				"Pega aquí la lista, de Moxfield, Arena, MTGO o en texto plano («4 Lightning Bolt», con su set y número si quieres). «Cargar lista» busca las cartas en Scryfall y reemplaza el deck; «Añadir» las pone al final. Arriba, «Sets» deja elegir cartas de un set entero y «Ejemplo» pone una lista para probar.",
			),
		},
		{
			ancla: "lista-opciones",
			titulo: markForTranslation("Importar y opciones"),
			texto: markForTranslation(
				"Añade las fichas solas o detéctalas después, importa un deck desde una URL de Archidekt, sube imágenes propias de cartas o un reverso, y elige el idioma de las cartas, qué impresión se usa y la calidad de la vista previa.",
			),
		},
		{
			ancla: "vista-barra",
			titulo: markForTranslation("La barra de la vista previa"),
			texto: markForTranslation(
				"Añade cartas o páginas, ordena el deck solo, oculta las cartas de doble cara, mira los reversos o la información de cada carta, abre las estadísticas (curva, maná, robo, precios y legalidad) y cambia el zoom (también con Ctrl + rueda).",
			),
			tactil: {
				texto: markForTranslation(
					"Añade cartas o páginas, ordena el deck solo, oculta las cartas de doble cara, mira los reversos o la información de cada carta, abre las estadísticas (curva, maná, robo, precios y legalidad) y cambia el zoom.",
				),
			},
		},
		{
			ancla: "vista-hojas",
			titulo: markForTranslation("Las hojas"),
			texto: markForTranslation(
				"Así saldrá el papel. Arrastra las cartas para cambiar su orden o suelta encima imágenes de tu equipo. Con clic derecho en una carta: cambiar la variante, editarla, vincularla, diseñarla, marcarla como opcional o banquillo, fijarla… Con Ctrl o Mayús eliges varias; Ctrl+Z deshace.",
			),
			tactil: {
				texto: markForTranslation(
					"Así saldrá el papel. Arrastra las cartas para cambiar su orden. Mantén pulsada una carta para ver todo lo que se le puede hacer: cambiar la variante, editarla, vincularla, diseñarla, marcarla como opcional o banquillo, fijarla…",
				),
			},
		},
		{
			ancla: "exportar-boton",
			titulo: markForTranslation("Exportar"),
			texto: markForTranslation(
				"«Exportar PDF» crea el fichero para imprimir. Los tres puntos copian la lista para Moxfield, Arena o MTGO, la guardan en .txt o guardan el deck con sus imágenes (.pbdeck) para llevarlo a otro equipo.",
			),
		},
		{
			ancla: "exportar-ajustes",
			titulo: markForTranslation("Cómo sale el papel"),
			texto: markForTranslation(
				"Papel y orientación, tamaño de carta (63 × 88, 63,5 × 88,9 o 65 × 90 mm, que llena justa una funda), separación y sangrado, guías de corte, doble cara, oscurecer bordes, alinear filas para el dúplex y presets de impresión. Todo se guarda con el deck y se deshace con Ctrl+Z.",
			),
			tactil: {
				texto: markForTranslation(
					"Papel y orientación, tamaño de carta (63 × 88, 63,5 × 88,9 o 65 × 90 mm, que llena justa una funda), separación y sangrado, guías de corte, doble cara, oscurecer bordes, alinear filas para el dúplex y presets de impresión. Todo se guarda con el deck.",
				),
			},
		},
		{
			ancla: "ajustes",
			titulo: markForTranslation("Ajustes"),
			texto: markForTranslation(
				"El idioma de la app, el tema y el aspecto, los nombres de las cartas en otros idiomas y las actualizaciones.",
			),
		},
		{
			ancla: "ayuda",
			titulo: markForTranslation("Para repasar"),
			texto: markForTranslation(
				"Este botón vuelve a abrir el tutorial de la pantalla en la que estés. Diseñar y Biblioteca tienen el suyo.",
			),
		},
	],
	disenar: [
		{
			titulo: markForTranslation("Diseñar: el editor de cartas"),
			texto: markForTranslation(
				"Aquí haces tus propias proxies: la app pinta cada carta con su marco, sus textos y tu ilustración, en el idioma que elijas, y el PDF la imprime a su medida.",
			),
		},
		{
			ancla: "disenar-lista",
			titulo: markForTranslation("Las cartas del deck"),
			texto: markForTranslation(
				"Elige la carta que quieres diseñar; cada una dice si está sin diseño, en borrador o lista. Arriba se busca por nombre, y con Alt+← y Alt+→ pasas a la anterior o a la siguiente.",
			),
			tactil: {
				texto: markForTranslation(
					"Elige la carta que quieres diseñar; cada una dice si está sin diseño, en borrador o lista. Arriba se busca por nombre.",
				),
			},
		},
		{
			ancla: "disenar-barra",
			titulo: markForTranslation("Herramientas del deck"),
			texto: markForTranslation(
				"«Renumerar» numera las cartas por el orden del deck, «Diseñar el deck» las hace todas de una vez, «Exportar imágenes» las guarda en PNG, «Colecciones» define un estilo común (marco, pie, ajustes) y «Letras, marcos y símbolos» añade letras, packs de marcos y símbolos.",
			),
			tactil: {
				texto: markForTranslation(
					"Todo esto está en el menú «⋯» de la barra de arriba: «Renumerar» numera las cartas por el orden del deck, «Diseñar el deck» las hace todas de una vez, «Exportar imágenes» las guarda en PNG, «Colecciones» define un estilo común (marco, pie, ajustes) y «Letras, marcos y símbolos» añade letras, packs de marcos y símbolos.",
				),
			},
		},
		{
			ancla: "disenar-vista",
			titulo: markForTranslation("La vista previa"),
			texto: markForTranslation(
				"La carta tal como se imprimirá. Elige el idioma del diseño, pasa de una parte o cara a otra (las partidas, las Secuelas y las de doble cara tienen dos, cada una con su ilustración) y enciende el margen de seguridad. Arrastra la ilustración para moverla y usa la rueda para acercarla.",
			),
			tactil: {
				texto: markForTranslation(
					"La carta tal como se imprimirá. Elige el idioma del diseño, pasa de una parte o cara a otra (las partidas, las Secuelas y las de doble cara tienen dos, cada una con su ilustración) y enciende el margen de seguridad. Arrastra la ilustración para moverla.",
				),
			},
		},
		{
			ancla: "disenar-incidencias",
			titulo: markForTranslation("Avisos"),
			texto: markForTranslation(
				"Lo que conviene revisar: textos que no caben, símbolos que faltan, cartas sin texto oficial en ese idioma… Haz clic para verlos; algunos se arreglan con un botón.",
			),
		},
		{
			ancla: "disenar-formulario",
			titulo: markForTranslation("Lo que se puede cambiar"),
			texto: markForTranslation(
				"Carta: estilo y colección. Textos: nombre, tipo, reglas y ambientación en cada idioma. Arte: sube, pega, baja de Scryfall o recorta la ilustración de cada parte y encuádrala. Marco: pack, color y caja de reglas. Pie: número, set y artista. Ajustes finos: altura y tamaño de cada texto, radios y más.",
			),
		},
		{
			ancla: "disenar-pie",
			titulo: markForTranslation("Guardar"),
			texto: markForTranslation(
				"Marca la carta como lista para imprimir, crea una variante con otro diseño, guarda o guarda y pasa a la siguiente. Los cambios no llegan al deck hasta que guardas.",
			),
		},
	],
	buscar: [
		{
			titulo: markForTranslation("Buscar cartas"),
			texto: markForTranslation(
				"Consulta cualquier carta de Magic sin tocar tu deck: su texto, legalidad, precio e impresiones.",
			),
		},
		{
			ancla: "buscar-campo",
			titulo: markForTranslation("Qué buscar"),
			texto: markForTranslation(
				"Escribe un nombre, en cualquier idioma, o usa la sintaxis de Scryfall (t:dragon c:r).",
			),
		},
		{
			ancla: "identificar-foto",
			titulo: markForTranslation("Identificar por foto"),
			texto: markForTranslation(
				"¿Tienes la carta delante? Suelta o elige una foto suya y se reconoce la carta y su impresión.",
			),
			tactil: {
				texto: markForTranslation(
					"¿Tienes la carta delante? Apunta con la cámara y se reconoce sola, con su impresión; puedes escanear varias seguidas.",
				),
			},
		},
		{
			ancla: "buscar-filtros",
			titulo: markForTranslation("Filtros"),
			texto: markForTranslation(
				"Afina por colores, tipo, rareza, formato, coste, set o idioma. Los resultados cambian solos.",
			),
		},
		{
			ancla: "buscar-resultados",
			titulo: markForTranslation("Los resultados"),
			texto: markForTranslation(
				"Abre una carta para ver su ficha y sus otras impresiones, y añádela al deck abierto si quieres.",
			),
		},
	],
	biblioteca: [
		{
			titulo: markForTranslation("La biblioteca"),
			texto: markForTranslation(
				"Todos tus decks, que se guardan solos mientras trabajas. Haz clic en uno para abrirlo.",
			),
		},
		{
			ancla: "biblioteca-barra",
			titulo: markForTranslation("Buscar y ordenar"),
			texto: markForTranslation(
				"Busca por nombre, carta o nota (Ctrl+F); filtra por colores, formato, idioma, favoritos o cartas diseñadas; ordena, agrupa y cambia entre cuadrícula y lista.",
			),
			tactil: {
				texto: markForTranslation(
					"Busca por nombre, carta o nota; filtra por colores, formato, idioma, favoritos o cartas diseñadas; ordena, agrupa y cambia entre cuadrícula y lista.",
				),
			},
		},
		{
			ancla: "biblioteca-acciones",
			titulo: markForTranslation("Nuevo, importar y espacio"),
			texto: markForTranslation(
				"Crea un deck vacío, importa un .pbdeck (un deck con sus imágenes) o libera el espacio de las imágenes que ya no usa ningún deck.",
			),
		},
		{
			ancla: "biblioteca-lateral",
			titulo: markForTranslation("Etiquetas y favoritos"),
			texto: markForTranslation(
				"Ordena tus decks con etiquetas propias (formato, idioma, estado…) y con favoritos. Ctrl + clic para elegir varias etiquetas a la vez.",
			),
			tactil: {
				texto: markForTranslation(
					"Ordena tus decks con etiquetas propias (formato, idioma, estado…) y con favoritos.",
				),
			},
		},
		{
			ancla: "biblioteca-decks",
			titulo: markForTranslation("Tus decks"),
			texto: markForTranslation(
				"Cada deck enseña sus colores, cartas, precio e idiomas. Con clic derecho o los tres puntos: abrir, renombrar, duplicar, etiquetas, idioma, propiedades (notas y portada), exportar .pbdeck o eliminar. Con Ctrl o Mayús eliges varios y actúas sobre todos.",
			),
			tactil: {
				texto: markForTranslation(
					"Cada deck enseña sus colores, cartas, precio e idiomas. Mantén pulsado uno para elegirlo y toca otros para sumar; en sus tres puntos: abrir, renombrar, duplicar, etiquetas, idioma, propiedades (notas y portada), exportar .pbdeck o eliminar.",
				),
			},
		},
	],
	mesa: [
		{
			titulo: markForTranslation("La mesa de juego"),
			texto: markForTranslation(
				"Juega con tus decks como en una mesa de verdad: sin reglas programadas, solo las cartas, la vida, los contadores y los dados. Tú decides qué pasa.",
			),
		},
		{
			ancla: "mesa-entrada",
			titulo: markForTranslation("Elige deck y formato"),
			texto: markForTranslation(
				"Elige un deck de la biblioteca, el formato, las vidas y las ayudas (robar y enderezar al empezar el turno). Cada deck puede tener su tapete. Si dejaste una partida a medias, aquí la sigues.",
			),
		},
		{
			ancla: "mesa-solitario",
			titulo: markForTranslation("Solitario"),
			texto: markForTranslation(
				"Prepara las imágenes (la primera vez tarda un poco con las cartas diseñadas) y reparte la mano inicial.",
			),
		},
		{
			ancla: "mesa-red",
			titulo: markForTranslation("Jugar en red"),
			texto: markForTranslation(
				"Crea una partida y pasa el código a tus amigos, o pega el suyo para jugar o mirar. Las cartas propias y los tapetes de cada uno llegan solos.",
			),
		},
		{
			ancla: "mesa-barra",
			titulo: markForTranslation("La barra de la mesa"),
			texto: markForTranslation(
				"El turno y su reloj, pausa, deshacer y rehacer, dados y monedas, fichas, el registro, el tapete, los atajos y terminar o reiniciar la partida.",
			),
			tactil: {
				texto: markForTranslation(
					"El turno y su reloj, pausa, deshacer y rehacer, dados y monedas, fichas, el registro, el tapete y terminar o reiniciar la partida.",
				),
			},
		},
		{
			ancla: "mesa-campo",
			titulo: markForTranslation("El campo"),
			texto: markForTranslation(
				"Arrastra las cartas a donde quieras; doble clic las gira. Con clic derecho en una carta, todo lo que se le puede hacer; en el campo vacío, enderezar todo, organizar o crear fichas. Arrastra en el vacío para elegir varias.",
			),
			tactil: {
				texto: markForTranslation(
					"Arrastra las cartas a donde quieras. Mantén pulsada una carta para ver todo lo que se le puede hacer; en el campo vacío, enderezar todo, organizar o crear fichas.",
				),
			},
		},
		{
			ancla: "mesa-mano",
			titulo: markForTranslation("La mano"),
			texto: markForTranslation(
				"Arrastra una carta al campo para jugarla, o a otra zona. Pasa el ratón por cualquier carta para verla en grande.",
			),
			tactil: {
				texto: markForTranslation(
					"Arrastra una carta al campo para jugarla, o a otra zona. Toca una carta para verla en grande.",
				),
			},
		},
		{
			ancla: "mesa-biblioteca",
			titulo: markForTranslation("La biblioteca"),
			texto: markForTranslation(
				"Un clic roba una carta. Con clic derecho: moler, escrutar, vigilar, buscar, revelar y lanzar, barajar… Con el ratón encima, del 1 al 9 roba esas cartas.",
			),
			tactil: {
				texto: markForTranslation(
					"Un toque roba una carta. Mantén pulsada la biblioteca: moler, escrutar, vigilar, buscar, revelar y lanzar, barajar…",
				),
			},
		},
		{
			ancla: "mesa-vida",
			titulo: markForTranslation("Tu vida"),
			texto: markForTranslation(
				"− y + (o la rueda) cambian la vida; los clics seguidos se juntan. Con clic derecho: daño, veneno, daño de comandante, contadores y designaciones.",
			),
			tactil: {
				texto: markForTranslation(
					"− y + cambian la vida; los toques seguidos se juntan. Mantén pulsada la vida: daño, veneno, daño de comandante, contadores y designaciones.",
				),
			},
		},
		{
			ancla: "mesa-tablero",
			titulo: markForTranslation("Atajos"),
			texto: markForTranslation(
				"Casi todo tiene su tecla (T gira, G al cementerio, H a la mano…). Pulsa ? para ver la lista. Ctrl+Z deshace, sin límite en solitario.",
			),
			tactil: {
				titulo: markForTranslation("Los menús"),
				texto: markForTranslation(
					"Mantén pulsada una carta, una zona o el campo vacío para abrir su menú: ahí está todo lo que en un teclado tiene su tecla. Deshacer y rehacer están en la barra de arriba.",
				),
			},
		},
	],
};
