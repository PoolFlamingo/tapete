/**
 * **Preferences saved by 4.1.** The `localStorage` keys never change (`proxybuilder.*`), but the
 * names and values inside are English since 4.2. Each reader passes what it parsed through here:
 * old names are read and the value is rewritten with the new ones. Only known names and values are
 * renamed; anything the person typed (custom counters, names) is left as it is.
 */

type Json = Record<string, unknown>;

/** A member's new name and, if its values were also renamed, how. */
type Rule = [name: string, value?: (v: unknown) => unknown];
type Rules = Record<string, Rule>;

function isObject(v: unknown): v is Json {
	return typeof v === "object" && v !== null && !Array.isArray(v);
}

/** Replaces a known value; any other one stays. */
const choice =
	(values: Record<string, string>) =>
	(v: unknown): unknown =>
		typeof v === "string" && Object.hasOwn(values, v) ? values[v] : v;

const list =
	(item: (v: unknown) => unknown) =>
	(v: unknown): unknown =>
		Array.isArray(v) ? v.map(item) : v;

/** The object with its members renamed; a member already under its new name wins. */
function renamed(v: unknown, rules: Rules): unknown {
	if (!isObject(v)) return v;
	const out: Json = {};
	for (const [key, value] of Object.entries(v)) {
		const rule = Object.hasOwn(rules, key) ? rules[key] : undefined;
		const name = rule ? rule[0] : key;
		if (name !== key && Object.hasOwn(v, name)) continue;
		out[name] = rule?.[1] ? rule[1](value) : value;
	}
	// Values of members that kept their name.
	for (const [old, [name, value]] of Object.entries(rules)) {
		if (value && old !== name && Object.hasOwn(v, name)) out[name] = value(v[name]);
	}
	return out;
}

const VIEWS = choice({ biblioteca: "library", buscar: "search", disenar: "design", mesa: "table" });

const BOARD_LAYOUT: Rules = {
	modo: [
		"mode",
		choice({
			unico: "single",
			dividido: "split",
			foco: "focus",
			rejilla: "grid",
			equipos: "teams",
			movil: "mobile",
		}),
	],
	tira: ["strip", choice({ arriba: "top", derecha: "right", abajo: "bottom" })],
	proporcion: ["ratio"],
};

const TABLE: Rules = {
	tamanoCartas: ["cardSize"],
	calidad: ["quality"],
	vistaGrande: ["largeView"],
	panelEstado: ["statusPanel"],
	reducirAnimaciones: ["reduceMotion"],
	sombras: ["shadows"],
	efecto3d: ["effect3d"],
	intensidad3d: [
		"intensity3d",
		choice({ suave: "soft", media: "medium", intensa: "strong", extrema: "extreme" }),
	],
	dados: ["dice"],
	volumen: ["volume"],
	sonidoDados: ["diceSounds"],
	sonidoCartas: ["cardSounds"],
	sonidoTurno: ["turnSounds"],
	sonidoChat: ["chatSounds"],
	efectosRepeticion: ["replayEffects"],
	sparring: [
		"sparring",
		choice({ apagado: "off", suave: "gentle", realista: "realistic", despiadado: "ruthless" }),
	],
	sparringVisto: ["sparringSeen"],
	clicSostenido: ["holdToOpenMenu"],
	ofrecerBono: ["offerBonus"],
	fantasma: ["ghost"],
	rivalesFantasma: ["ghostOpponents"],
	movimientoEnVivo: ["liveMovement"],
	seguirTurnoLocal: ["followTurnLocal"],
	seguirTurnoEscritorio: ["followTurnDesktop"],
	barraOculta: ["barHidden"],
	ruletaEmpieza: ["startingRoulette"],
	disposicion: [
		"boardLayouts",
		(v) =>
			isObject(v)
				? Object.fromEntries(Object.entries(v).map(([n, c]) => [n, renamed(c, BOARD_LAYOUT)]))
				: v,
	],
	contadoresPropios: ["customCounters"],
	contadoresFavoritos: ["favoriteCounters"],
};

const SCREEN: Rules = {
	calidadVista: ["previewQuality"],
	pedirConfirmacionAlCargar: ["confirmOnLoad"],
	infoCarta: ["cardInfo"],
	actualizarSola: ["autoUpdate"],
	disenarCopias: ["designCopies"],
	tutorialesVistos: ["seenTutorials", list(VIEWS)],
	mesa: ["table", (v) => renamed(v, TABLE)],
};

const LIBRARY: Rules = {
	vista: ["view", choice({ cuadricula: "grid", lista: "list" })],
	orden: [
		"sort",
		choice({
			modificado: "modified",
			creado: "created",
			abierto: "opened",
			nombre: "name",
			cartas: "cards",
			precio: "price",
			coste: "cost",
			colores: "colors",
		}),
	],
	ascendente: ["ascending"],
	agrupar: [
		"groupBy",
		choice({ ninguno: "none", etiqueta: "tag", clase: "kind", idioma: "language" }),
	],
	tamano: ["size"],
	lateral: ["sidebar"],
	favoritosArriba: ["favoritesFirst"],
};

const THEME: Rules = { nombre: ["name"], muestra: ["swatch"] };

const PANELS: Rules = {
	izquierda: ["left"],
	centro: ["center"],
	derecha: ["right"],
	lista: ["list"],
	opciones: ["options"],
	vista: ["preview"],
	formulario: ["form"],
};

export const upgradeScreenPrefs = (v: unknown) => renamed(v, SCREEN);
export const upgradeLibraryPrefs = (v: unknown) => renamed(v, LIBRARY);
export const upgradeThemes = (v: unknown) => list((t) => renamed(t, THEME))(v);

/** Reads and parses `key`, upgrading and rewriting it if it still had old names. */
export function readUpgraded(key: string, upgrade: (v: unknown) => unknown): unknown {
	const raw = localStorage.getItem(key);
	if (!raw) return null;
	const parsed: unknown = JSON.parse(raw);
	const upgraded = upgrade(parsed);
	const text = JSON.stringify(upgraded);
	if (text !== JSON.stringify(parsed)) {
		try {
			localStorage.setItem(key, text);
		} catch {
			// It is upgraded again next time.
		}
	}
	return upgraded;
}

/** The panel sizes `react-resizable-panels` keeps, with the panels' new ids. */
export function upgradePanelLayouts(groups: string[]) {
	for (const group of groups) {
		const key = `react-resizable-panels:${group}`;
		try {
			readUpgraded(key, (v) => renamed(v, PANELS));
		} catch {
			// A broken value: the panels start with their own sizes.
		}
	}
}
