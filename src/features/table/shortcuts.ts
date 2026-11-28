import type { CardId } from "@/bindings/CardId";
import { markForTranslation } from "@/components/language-provider";
import { boardOf, useTable } from "@/stores/table-store";
import { actionTargets, perform, positions } from "./actions";
import { PINGS, pingAfterChoosing, QUICK_MESSAGES } from "./chat-logic";
import * as op from "./operations";
import { useScreen } from "./screen";
import { toggleResponse } from "./viewing";

/**
 * **Los atajos de teclado de la mesa**, en una sola tabla (la de Playgroup,
 * `inventario-playgroup.md` §17). Cada uno vale en un contexto: con el ratón
 * sobre una carta (o con cartas elegidas), sobre la biblioteca o en toda la
 * mesa. Los menús enseñan la tecla a la derecha de cada opción; `?` abre la
 * lista entera. El test comprueba que no se repite ninguna tecla en el mismo
 * contexto.
 */

export type ShortcutContext = "carta" | "biblioteca" | "mesa";

export type Shortcut = {
	contexto: ShortcutContext;
	/** Como se escribe en `KeyboardEvent.key` (con `Mayús+` o `Ctrl+` delante). */
	tecla: string;
	nombre: string;
	hacer: (card: CardId | null) => void;
};

const withCard = (f: (id: CardId) => unknown) => (id: CardId | null) => {
	if (id !== null) void f(id);
};

/** De quién es la biblioteca bajo el ratón: la del tablero grande. */
const libraryOwner = () => boardOf(useTable.getState());

export const SHORTCUTS: Shortcut[] = [
	// ── Carta (bajo el ratón o elegida) ──
	{
		contexto: "carta",
		tecla: "t",
		nombre: markForTranslation("Girar / enderezar"),
		hacer: withCard(op.tap),
	},
	{
		contexto: "carta",
		tecla: "r",
		nombre: markForTranslation("Transformar"),
		hacer: withCard(op.transform),
	},
	{
		contexto: "carta",
		tecla: "f",
		nombre: markForTranslation("Boca abajo"),
		hacer: withCard(op.turnFaceDown),
	},
	{
		contexto: "carta",
		tecla: "c",
		nombre: markForTranslation("Añadir contador"),
		hacer: withCard((id) =>
			useScreen.getState().abrir({ tipo: "contador", cartas: actionTargets(id) }),
		),
	},
	{
		contexto: "carta",
		tecla: "+",
		nombre: markForTranslation("Añadir +1/+1"),
		hacer: withCard((id) => op.plusOne(id, 1)),
	},
	{
		contexto: "carta",
		tecla: "=",
		nombre: markForTranslation("Añadir +1/+1"),
		hacer: withCard((id) => op.plusOne(id, 1)),
	},
	{
		contexto: "carta",
		tecla: "-",
		nombre: markForTranslation("Quitar +1/+1"),
		hacer: withCard((id) => op.plusOne(id, -1)),
	},
	{
		contexto: "carta",
		tecla: "m",
		nombre: markForTranslation("Mostrar a todos / dejar de mostrar"),
		hacer: withCard(op.toggleShown),
	},
	{
		contexto: "carta",
		tecla: "x",
		nombre: markForTranslation("Fuerza y resistencia"),
		hacer: withCard((id) => useScreen.getState().abrir({ tipo: "pt", carta: id })),
	},
	{
		contexto: "carta",
		tecla: "g",
		nombre: markForTranslation("Al cementerio"),
		hacer: withCard((id) => op.moveToZone(id, "cementerio")),
	},
	{
		contexto: "carta",
		tecla: "h",
		nombre: markForTranslation("A la mano"),
		hacer: withCard((id) => op.moveToZone(id, "mano")),
	},
	{
		contexto: "carta",
		tecla: "e",
		nombre: markForTranslation("Al exilio"),
		hacer: withCard((id) => op.moveToZone(id, "exilio")),
	},
	{
		contexto: "carta",
		tecla: "Mayús+E",
		nombre: markForTranslation("Al exilio boca abajo"),
		hacer: withCard(op.exileFaceDown),
	},
	{
		contexto: "carta",
		tecla: "s",
		nombre: markForTranslation("Barajar en la biblioteca"),
		hacer: withCard(op.shuffleIn),
	},
	{
		contexto: "carta",
		tecla: "b",
		nombre: markForTranslation("Abajo de la biblioteca"),
		hacer: withCard((id) => op.moveToZone(id, "biblioteca", positions.abajo)),
	},
	{
		contexto: "carta",
		tecla: "i",
		nombre: markForTranslation("Inspeccionar"),
		hacer: withCard(op.inspect),
	},
	{
		contexto: "carta",
		tecla: "p",
		nombre: markForTranslation("Resaltar"),
		hacer: withCard(op.toggleHighlight),
	},
	{
		contexto: "carta",
		tecla: "a",
		nombre: markForTranslation("Adjuntar a…"),
		hacer: withCard(op.startAttaching),
	},
	{
		contexto: "carta",
		tecla: "d",
		nombre: markForTranslation("Atacar / objetivo"),
		hacer: withCard((id) => op.arrow(id)),
	},
	{
		contexto: "carta",
		tecla: "o",
		nombre: markForTranslation("Sacar una del montón"),
		hacer: withCard((id) => op.takeFromPile(id)),
	},
	// ── Biblioteca (con el ratón encima: la del tablero grande, que en red puede
	// ser la de otro, como en su menú) ──
	{
		contexto: "biblioteca",
		tecla: "d",
		nombre: markForTranslation("Robar"),
		hacer: () => op.drawCards(1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "s",
		nombre: markForTranslation("Escrutar"),
		hacer: () => op.look("escrutar", "arriba", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "u",
		nombre: markForTranslation("Vigilar"),
		hacer: () => op.look("vigilar", "arriba", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "m",
		nombre: markForTranslation("Moler"),
		hacer: () => op.mill(1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "e",
		nombre: markForTranslation("Exiliar la de arriba"),
		hacer: () => op.exileFromTop("normal", 1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "Mayús+E",
		nombre: markForTranslation("Exiliar la de arriba boca abajo"),
		hacer: () => op.exileFromTop("bocaAbajo", 1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "v",
		nombre: markForTranslation("Ver la biblioteca"),
		hacer: () => op.search("todo", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "t",
		nombre: markForTranslation("Buscar una carta"),
		hacer: () => op.search("todo", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "l",
		nombre: markForTranslation("Buscar una tierra"),
		hacer: () => op.search("tierra", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "h",
		nombre: markForTranslation("Barajar"),
		hacer: () => op.shuffle(libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "o",
		nombre: markForTranslation("Mirar la de arriba"),
		hacer: () => op.look("mirar", "arriba", libraryOwner()),
	},
	// ── Toda la mesa ──
	{
		contexto: "mesa",
		tecla: "u",
		nombre: markForTranslation("Enderezar todo"),
		hacer: () => op.untapAll(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+z",
		nombre: markForTranslation("Deshacer"),
		hacer: () => op.undo(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+y",
		nombre: markForTranslation("Rehacer"),
		hacer: () => op.redo(),
	},
	{
		contexto: "mesa",
		tecla: "Mayús+R",
		nombre: markForTranslation("Responder / volver al turno"),
		hacer: () => void toggleResponse(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+Enter",
		nombre: markForTranslation("Pasar el turno"),
		hacer: () => op.passTurn(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+a",
		nombre: markForTranslation("Elegir todo el campo"),
		hacer: () => {
			const m = useTable.getState();
			const me = m.yo ?? 0;
			m.seleccionar(m.zonas[`${me}:campo`]?.cartas ?? []);
		},
	},
	// ── Chat, avisos y señales (los maneja `chat.tsx`: tecla por código físico) ──
	{
		contexto: "mesa",
		tecla: "Enter",
		nombre: markForTranslation("Escribir en el chat"),
		hacer: () => useScreen.getState().setPanel("chat"),
	},
	...QUICK_MESSAGES.map(
		(a): Shortcut => ({
			contexto: "mesa",
			tecla: a.tecla,
			nombre: a.texto,
			hacer: () => void perform({ que: "aviso", tipo: a.tipo }),
		}),
	),
	...PINGS.map(
		(s): Shortcut => ({
			contexto: "mesa",
			tecla: s.tecla,
			nombre: s.atajo,
			hacer: () => {
				const m = useTable.getState();
				const me = m.yo;
				if (me === null) return;
				const next = pingAfterChoosing(m.jugadores[me]?.senal ?? null, s.senal);
				void perform({ que: "senal", senal: next });
			},
		}),
	),
	{
		contexto: "mesa",
		tecla: "Escape",
		nombre: markForTranslation("Soltar la selección"),
		hacer: () => {
			useTable.getState().seleccionar([]);
			useScreen.getState().setModo(null);
		},
	},
	{
		contexto: "mesa",
		tecla: "?",
		nombre: markForTranslation("Atajos de teclado"),
		hacer: () => useScreen.getState().abrir({ tipo: "atajos" }),
	},
	{
		contexto: "mesa",
		tecla: "Mayús+?",
		nombre: markForTranslation("Atajos de teclado"),
		hacer: () => useScreen.getState().abrir({ tipo: "atajos" }),
	},
];

/** Cómo se escribe la tecla de un evento en la tabla. */
export function keyOf(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey">): string {
	const letter = e.key.length === 1 ? e.key.toLowerCase() : e.key;
	const mods =
		(e.ctrlKey || e.metaKey ? "Ctrl+" : "") +
		(e.shiftKey && e.key.length === 1 && /[a-z]/i.test(e.key) ? "Mayús+" : "");
	// Mayús con letra se escribe con la letra en mayúscula.
	return mods.includes("Mayús+") ? `${mods}${letter.toUpperCase()}` : `${mods}${letter}`;
}

/** La tecla de una acción para enseñarla en un menú. */
export function shortcutKeyFor(context: ShortcutContext, name: string): string | undefined {
	const a = SHORTCUTS.find((x) => x.contexto === context && x.nombre === name);
	return a ? prettyKey(a.tecla) : undefined;
}

export function prettyKey(keyName: string): string {
	return keyName.length === 1 ? keyName.toUpperCase() : keyName;
}

/**
 * El atajo de una tecla: primero el de la carta (si hay una bajo el ratón o
 * elegida), luego el de la biblioteca (con el ratón encima) y luego el de la
 * mesa. 1–9 sobre la biblioteca roba esas.
 */
export function shortcutFor(
	keyName: string,
	card: CardId | null,
	overLibrary: boolean,
): (() => void) | null {
	if (overLibrary && /^[1-9]$/.test(keyName))
		return () => void op.drawCards(Number(keyName), libraryOwner());
	const search = (c: ShortcutContext) =>
		SHORTCUTS.find((a) => a.contexto === c && a.tecla === keyName);
	const a =
		(card !== null ? search("carta") : undefined) ??
		(overLibrary ? search("biblioteca") : undefined) ??
		search("mesa");
	if (!a) return null;
	return () => a.hacer(card);
}
