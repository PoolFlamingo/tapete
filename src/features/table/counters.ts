import { CARD_COUNTERS, KEYWORDS, OTHER_COUNTERS, PLAYER_COUNTERS, PT_COUNTERS } from "./colors";

/**
 * Los contadores **temporales**: un tipo que empieza por `~` se pierde al
 * terminar el turno (lo borra el motor, `mesa::modelo::PREFIJO_TEMPORAL`).
 * Vale para los contadores y para los de palabra clave, así que la pantalla
 * siempre pinta el nombre sin el prefijo y con el reloj.
 */
export const TEMP_PREFIX = "~";

export const isTemporary = (kind: string) => kind.startsWith(TEMP_PREFIX);

/** El tipo sin el prefijo de temporal. */
export const withoutTemporary = (kind: string) => (isTemporary(kind) ? kind.slice(1) : kind);

/** El tipo como temporal (`si`) o como permanente. */
export const withTemporary = (kind: string, on: boolean) =>
	on ? `${TEMP_PREFIX}${withoutTemporary(kind)}` : withoutTemporary(kind);

/** Los contadores de maná de una carta (`mana-W`…): los mismos tipos que los de jugador. */
export const MANA_COUNTERS = PLAYER_COUNTERS.filter((c) => c.tipo.startsWith("mana-"));

/** Los colores con los que se pintan las bolitas de maná. */
export const MANA_COLORS: Record<string, string> = {
	W: "#fef3c7",
	U: "#38bdf8",
	B: "#57534e",
	R: "#ef4444",
	G: "#22c55e",
	C: "#a8a29e",
};

/** La letra del maná de un tipo (`mana-R` → `R`), o `null` si no es de maná. */
export function manaOf(kind: string): string | null {
	const m = /^mana-([WUBRGC])$/.exec(withoutTemporary(kind));
	return m?.[1] ?? null;
}

const KNOWN = new Map(
	[...CARD_COUNTERS, ...MANA_COUNTERS, ...OTHER_COUNTERS, ...KEYWORDS].map((c) => [
		c.tipo,
		c.nombre,
	]),
);

/**
 * El nombre que se enseña de un tipo de contador o de palabra clave (sin el
 * prefijo de temporal): el traducido si está en el catálogo y, si lo escribió
 * el jugador, tal cual.
 */
export function counterName(kind: string, t: (s: string) => string): string {
	const base = withoutTemporary(kind);
	const name = KNOWN.get(base);
	return name ? t(name) : base;
}

/** El nombre de un tipo para el registro de la partida: el temporal lo dice. */
export function logName(kind: string, t: (s: string) => string): string {
	const name = counterName(kind, t);
	return isTemporary(kind) ? `${name} (${t("Temporary").toLowerCase()})` : name;
}

/** Cuántos contadores propios se recuerdan (los más recientes). */
export const MAX_CUSTOM = 40;

/**
 * Los contadores de carta del catálogo, los que ofrece «Añadir contador» (sin
 * las palabras clave, que son otra cosa: escribir «Volar» no es la palabra clave).
 */
const CARD_COUNTER_NAMES = new Map(
	[
		...CARD_COUNTERS,
		...MANA_COUNTERS,
		...PT_COUNTERS.map((c) => ({ tipo: c, nombre: c })),
		...OTHER_COUNTERS,
	].map((c) => [c.tipo, c.nombre]),
);

/** Si un tipo (sin el prefijo de temporal) es de los contadores de carta del catálogo. */
export const isFromCatalog = (kind: string) => CARD_COUNTER_NAMES.has(withoutTemporary(kind));

const equals = (a: string, b: string) => a.toLocaleLowerCase() === b.toLocaleLowerCase();

/**
 * El tipo de lo que se escribe a mano: si coincide (sin mirar mayúsculas) con
 * el tipo o con el nombre traducido de uno del catálogo, ese; si no, el texto
 * tal cual. Así escribir «Escudo» pone el contador `shield`, que se traduce y
 * se pinta como los demás, y no uno propio que se llama igual.
 */
export function typedKind(text: string, t: (s: string) => string): string {
	const clean = text.trim();
	if (!clean) return "";
	for (const [kind, name] of CARD_COUNTER_NAMES) {
		if (equals(kind, clean) || equals(t(name), clean)) return kind;
	}
	return clean;
}

/**
 * La lista de contadores propios tras usar `tipo`: si no es del catálogo, va
 * el primero (sin repetirse, sin mirar mayúsculas, y sin el prefijo de
 * temporal, que es un interruptor aparte). Devuelve la misma lista si no cambia.
 */
export function rememberCustom(list: string[], kind: string): string[] {
	const base = withoutTemporary(kind).trim();
	if (!base || isFromCatalog(base)) return list;
	if (list[0] === base) return list;
	return [base, ...list.filter((x) => !equals(x, base))].slice(0, MAX_CUSTOM);
}

/** Pone o quita `tipo` (sin el prefijo de temporal) de los favoritos. */
export function toggleFavorite(list: string[], kind: string): string[] {
	const base = withoutTemporary(kind).trim();
	if (!base) return list;
	return list.includes(base) ? list.filter((x) => x !== base) : [...list, base];
}
