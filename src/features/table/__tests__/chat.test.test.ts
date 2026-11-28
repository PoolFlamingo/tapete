import { describe, expect, it } from "vitest";
import type { Event } from "@/bindings/Event";
import {
	chatMessages,
	communicationKey,
	eventMessage,
	FRIENDLY_MESSAGES,
	PINGS,
	pingAfterChoosing,
	QUICK_MESSAGES,
	quickMessageText,
} from "../chat-logic";
import { SHORTCUTS } from "../shortcuts";

const ev = (seq: number, id: number, change: Event["cambio"]): Event => ({
	seq,
	tMs: seq * 1000,
	actor: { tipo: "jugador", id },
	cambio: change,
});
const chat = (seq: number, id: number, text: string) =>
	ev(seq, id, { tipo: "accion", accion: { que: "chat", texto: text } });

describe("mensajes del chat", () => {
	const log: Event[] = [
		chat(1, 0, "hola"),
		ev(2, 1, { tipo: "accion", accion: { que: "aviso", tipo: "espera" } }),
		ev(3, 1, { tipo: "accion", accion: { que: "robar", n: 1 } }),
		chat(4, 2, "ruido"),
		{ ...chat(5, 0, "de la mesa"), actor: { tipo: "mesa" } },
	];
	it("solo salen el chat y los avisos de jugadores", () => {
		expect(chatMessages(log, []).map((m) => m.seq)).toEqual([1, 2, 4]);
		expect(eventMessage(log[2] as Event)).toBeNull();
		expect(eventMessage(log[1] as Event)?.aviso).toBe("espera");
	});
	it("silenciar a alguien oculta sus mensajes y avisos", () => {
		expect(chatMessages(log, [1]).map((m) => m.seq)).toEqual([1, 4]);
		expect(chatMessages(log, [0, 1, 2])).toEqual([]);
	});
});

describe("teclas de avisos y señales", () => {
	const e = (code: string, o: Partial<KeyboardEvent> = {}) => ({
		code,
		ctrlKey: false,
		metaKey: false,
		shiftKey: false,
		altKey: false,
		...o,
	});
	it("Alt+dígito y Ctrl+Mayús+dígito, por el código físico", () => {
		expect(communicationKey(e("Digit1", { altKey: true }))).toBe("Alt+1");
		expect(communicationKey(e("Digit3", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Mayús+3");
		expect(communicationKey(e("Digit3", { metaKey: true, shiftKey: true }))).toBe("Ctrl+Mayús+3");
	});
	it("otras combinaciones no son de comunicación", () => {
		expect(communicationKey(e("Digit1"))).toBeNull();
		expect(communicationKey(e("Digit1", { ctrlKey: true }))).toBeNull();
		expect(communicationKey(e("KeyA", { altKey: true }))).toBeNull();
	});
	it("cada aviso y cada señal tiene su atajo en la tabla, sin repetir", () => {
		const keys = SHORTCUTS.filter((a) => a.contexto === "mesa").map((a) => a.tecla);
		for (const a of QUICK_MESSAGES) expect(keys).toContain(a.tecla);
		for (const s of PINGS) expect(keys).toContain(s.tecla);
		expect(new Set(keys).size).toBe(keys.length);
	});
});

describe("frases amigables", () => {
	it("cada una es un aviso distinto, con texto, y se lee igual que los de siempre", () => {
		const kinds = FRIENDLY_MESSAGES.map((a) => a.tipo);
		expect(new Set(kinds).size).toBe(kinds.length);
		for (const a of FRIENDLY_MESSAGES) {
			expect(a.texto).not.toBe("");
			expect(quickMessageText(a.tipo)).toBe(a.texto);
			expect(QUICK_MESSAGES.some((x) => x.tipo === a.tipo)).toBe(false);
		}
	});
});

describe("señales", () => {
	it("la misma otra vez la quita", () => {
		expect(pingAfterChoosing(null, "espera")).toBe("espera");
		expect(pingAfterChoosing("espera", "espera")).toBeNull();
		expect(pingAfterChoosing("espera", "pensando")).toBe("pensando");
	});
});
