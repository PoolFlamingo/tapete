import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { Event } from "@/bindings/Event";
import { eventSound, SOUND_GROUP } from "../sounds";

const action = (a: Action, actor = 0): Event => ({
	seq: 1,
	tMs: 0,
	actor: { tipo: "jugador", id: actor },
	cambio: { tipo: "accion", accion: a },
});
const handleMove = (zone: "campo" | "mano"): Action => ({
	que: "mover",
	cartas: [1],
	a: { zona: { tipo: "de", zona: zone }, jugador: null, sitio: "arriba" } as never,
	como: null,
});

describe("sound of each event", () => {
	it("cards: draw, shuffle, tap and play", () => {
		expect(eventSound(action({ que: "robar", n: 1 }), 0, 0)).toBe("robar");
		expect(eventSound(action({ que: "barajar" }), 0, 0)).toBe("barajar");
		expect(eventSound(action({ que: "girar", cartas: [1] } as never), 0, 0)).toBe("girar");
		expect(eventSound(action(handleMove("campo")), 0, 0)).toBe("jugar");
		expect(eventSound(action(handleMove("mano")), 0, 0)).toBe("mover");
	});
	it("passing the turn sounds different if it comes to me", () => {
		expect(eventSound(action({ que: "pasarTurno" }), 0, 0)).toBe("tuTurno");
		expect(eventSound(action({ que: "pasarTurno" }), 0, 1)).toBe("turno");
		expect(eventSound(action({ que: "pasarTurno" }), null, 1)).toBe("turno");
	});
	it("my messages make no sound for me, other people's do", () => {
		const chat: Action = { que: "chat", texto: "hola" };
		expect(eventSound(action(chat, 0), 0, 0)).toBeNull();
		expect(eventSound(action(chat, 1), 0, 0)).toBe("chat");
		expect(eventSound(action({ que: "aviso", tipo: "ok" }, 1), 0, 0)).toBe("chat");
	});
	it("everything else is silent and another game shuffles", () => {
		expect(eventSound(action({ que: "vida", jugador: 0, delta: 1 }), 0, 0)).toBeNull();
		const other: Event = {
			...action({ que: "robar", n: 1 }),
			cambio: { tipo: "restaurar", deshecho: null },
		};
		expect(eventSound(other, 0, 0)).toBe("barajar");
		const undo: Event = { ...other, cambio: { tipo: "restaurar", deshecho: 3 } };
		expect(eventSound(undo, 0, 0)).toBeNull();
	});
	it("every sound belongs to a switch", () => {
		for (const g of Object.values(SOUND_GROUP)) {
			expect(["cartas", "turno", "chat"]).toContain(g);
		}
	});
});
