import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { Event } from "@/bindings/Event";
import type { Note } from "@/bindings/Note";
import { eventText } from "../event-texts";
import { visibleInLog } from "../log-logic";
import { splitNotes } from "../note-logic";

const t = (source: string, vars?: Record<string, string | number>) =>
	source.replace(/\{(\w+)\}/g, (_, k: string) => String(vars?.[k] ?? `{${k}}`));

const note = (id: number, author: number, extra: Partial<Note> = {}): Note => ({
	id,
	autor: author,
	texto: `n${id}`,
	temporal: false,
	privada: false,
	...extra,
});

const enlargeEvent = (action: Action): Event => ({
	seq: 1,
	tMs: 0,
	actor: { tipo: "jugador", id: 0 },
	cambio: { tipo: "accion", accion: action },
});

describe("repartirNotas", () => {
	it("separa las mías de las de los demás, por asiento y por orden de creación", () => {
		const notes = [note(4, 2), note(1, 0), note(3, 1), note(2, 0), note(5, 1)];
		const r = splitNotes(notes, 0, [0, 1, 2]);
		expect(r.mias.map((n) => n.id)).toEqual([1, 2]);
		expect(r.ajenas.map((a) => [a.autor, a.notas.map((n) => n.id)])).toEqual([
			[1, [3, 5]],
			[2, [4]],
		]);
	});

	it("un espectador no tiene notas propias y los asientos sin notas no salen", () => {
		const r = splitNotes([note(1, 1)], null, [0, 1, 2]);
		expect(r.mias).toEqual([]);
		expect(r.ajenas.map((a) => a.autor)).toEqual([1]);
	});
});

describe("notas en el registro", () => {
	it("una privada no sale, ni se nombra al borrar", () => {
		const isPrivate = {
			que: "ponerNota",
			texto: "secreto",
			temporal: false,
			privada: true,
		} as const;
		expect(visibleInLog(enlargeEvent(isPrivate))).toBe(false);
		expect(
			visibleInLog(
				enlargeEvent({ que: "editarNota", id: 1, texto: "x", temporal: false, privada: true }),
			),
		).toBe(false);
		expect(visibleInLog(enlargeEvent({ que: "quitarNota", id: 1 }))).toBe(false);
	});

	it("una pública sale con su texto", () => {
		const e = enlargeEvent({
			que: "ponerNota",
			texto: "3 de maná",
			temporal: true,
			privada: false,
		});
		expect(visibleInLog(e)).toBe(true);
		expect(eventText(e, { cartas: {}, jugadores: {} }, t)).toBe("? apunta una nota: «3 de maná»");
	});

	it("lo que no es una nota sigue saliendo", () => {
		expect(visibleInLog(enlargeEvent({ que: "barajar" }))).toBe(true);
	});
});
