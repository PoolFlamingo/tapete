/**
 * El teclado de la pantalla no tape lo que se escribe (plan del móvil, M2.3).
 *
 * En la vista web de Android el teclado solo encoge el `visualViewport`: ni
 * `100%` ni `dvh` se enteran. Así que se mide el visor y se deja en `<html>`:
 *
 * - `--alto-visible`: el alto del visor en px, que el shell usa para su alto;
 * - `data-teclado`: presente mientras el teclado está abierto (la barra de
 *   pestañas de abajo se esconde para no quitar sitio).
 *
 * La cuenta (`crearVigilaTeclado`) es pura y se prueba sin pantalla.
 */

/** Lo que tiene que haber encogido el visor para decir que hay un teclado, en px. */
export const KEYBOARD_THRESHOLD = 120;

export interface ViewportMeasurements {
	/** `window.innerWidth`. */
	ancho: number;
	/** `window.innerHeight`. */
	altoVentana: number;
	/** `visualViewport.height`. */
	altoVisual: number;
	/** `visualViewport.offsetTop`. */
	arriba: number;
	/** Si hay un campo de texto con el foco (sin él no puede haber teclado).
	 *  Sin dato, como si lo hubiera. */
	editando?: boolean;
}

export interface ViewportState {
	abierto: boolean;
	/** El alto que queda a la vista, en px. */
	altoVisible: number;
}

/**
 * Recuerda el mayor alto que ha tenido la ventana con este ancho (el de sin
 * teclado) y dice cuánto ha encogido el visor respecto a él. Girar la pantalla
 * (cambia el ancho) o cambiar mucho el alto de la ventana lo reinicia.
 */
export function createKeyboardWatcher() {
	let width = 0;
	let lastWindowHeight = 0;
	let tallest = 0;
	return (m: ViewportMeasurements): ViewportState => {
		// Girar (cambia el ancho) vuelve a medir. Si cambia el alto de la ventana
		// sin nada que escribir (pantalla dividida, ventana flotante), también:
		// con un campo con el foco puede ser el propio teclado encogiéndola.
		const windowChanged = m.altoVentana !== lastWindowHeight && m.editando === false;
		if (m.ancho !== width || windowChanged) {
			width = m.ancho;
			lastWindowHeight = m.altoVentana;
			tallest = 0;
		}
		tallest = Math.max(tallest, m.altoVentana, m.altoVisual + m.arriba);
		const covered = tallest - (m.altoVisual + m.arriba);
		const isOpen = covered > KEYBOARD_THRESHOLD && m.editando !== false;
		return {
			abierto: isOpen,
			// Con el teclado, desde arriba hasta donde empieza; sin él, todo.
			altoVisible: isOpen ? Math.max(0, m.altoVisual + m.arriba) : m.altoVentana,
		};
	};
}

/**
 * Los campos que se traen a la vista al salir el teclado. Un `textarea` no:
 * el de la lista de cartas crece con el texto (sin scroll propio) y el
 * navegador ya lleva el cursor a la vista al escribir; forzar el campo entero
 * lo mandaría al principio.
 */
const FIELD = "input, [contenteditable='true']";

/** Engancha el visor a `<html>`. Devuelve cómo soltarlo. */
export function hookKeyboard(): () => void {
	const viewport = typeof window === "undefined" ? undefined : window.visualViewport;
	if (!viewport) return () => {};
	const root = document.documentElement;
	const watcher = createKeyboardWatcher();
	let frame = 0;
	let wasOpen = false;

	const measure = () => {
		frame = 0;
		const e = watcher({
			ancho: window.innerWidth,
			altoVentana: window.innerHeight,
			altoVisual: viewport.height,
			arriba: viewport.offsetTop,
			editando:
				document.activeElement instanceof HTMLElement &&
				document.activeElement.matches("input, textarea, select, [contenteditable='true']"),
		});
		root.style.setProperty("--alto-visible", `${e.altoVisible}px`);
		if (e.abierto) root.dataset.teclado = "";
		else delete root.dataset.teclado;
		// Al abrirse el teclado, el campo que se escribe se trae a la vista, y se sigue trayendo
		// durante medio segundo: el alto de los diálogos lo pone React (`use-alto-visible.ts`) y
		// encoge con una transición de ~200 ms; con solo la primera vez, un campo de un diálogo
		// de lado (~150 dp a la vista) se quedaba debajo del teclado.
		if (e.abierto && !wasOpen) {
			const field = document.activeElement;
			if (field instanceof HTMLElement && field.matches(FIELD)) {
				const target = performance.now() + 500;
				const bringIntoView = () => {
					if (document.activeElement !== field) return;
					field.scrollIntoView({ block: "nearest" });
					if (performance.now() < target) requestAnimationFrame(bringIntoView);
				};
				bringIntoView();
			}
		}
		wasOpen = e.abierto;
	};
	const fetchNow = () => {
		if (frame === 0) frame = requestAnimationFrame(measure);
	};
	viewport.addEventListener("resize", fetchNow);
	viewport.addEventListener("scroll", fetchNow);
	window.addEventListener("orientationchange", fetchNow);
	measure();
	return () => {
		viewport.removeEventListener("resize", fetchNow);
		viewport.removeEventListener("scroll", fetchNow);
		window.removeEventListener("orientationchange", fetchNow);
		if (frame !== 0) cancelAnimationFrame(frame);
		root.style.removeProperty("--alto-visible");
		delete root.dataset.teclado;
	};
}
