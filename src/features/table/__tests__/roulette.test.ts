// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import type { TableView } from "@/bindings/TableView";
import { useUi } from "@/stores/ui-store";
import {
	braking,
	brakingAngle,
	isGameNotStarted,
	SPIN_SPEED,
	sectorPath,
	sectorUnderNeedle,
	truncateName,
} from "../roulette/math";
import { angleOf, close, needsRoulette, startSpin, stop, useRoulette } from "../roulette/state";

describe("la ruleta de quién empieza", () => {
	it("acaba siempre en quien ha decidido el motor, venga de donde venga", () => {
		for (const n of [2, 3, 4, 7, 10]) {
			for (let winner = 0; winner < n; winner++) {
				for (const angle of [0, 17, 359.5, 1234.5]) {
					for (const random of [0, 0.5, 1]) {
						const f = braking(angle, winner, n, random);
						expect(sectorUnderNeedle(f.objetivo, n)).toBe(winner);
					}
				}
			}
		}
	});

	it("da al menos una vuelta más y no se pasa de dos", () => {
		for (const angle of [0, 90, 720.25]) {
			const f = braking(angle, 1, 4, 0.5);
			expect(f.objetivo - angle).toBeGreaterThanOrEqual(360);
			expect(f.objetivo - angle).toBeLessThan(720);
		}
	});

	it("frena sin tirón: sigue a la velocidad a la que venía y no se pasa nunca", () => {
		const f = braking(100, 0, 4, 0.5);
		const step = 1;
		const speed = ((brakingAngle(f, step) - f.desde) / step) * 1000;
		expect(Math.abs(speed - SPIN_SPEED) / SPIN_SPEED).toBeLessThan(0.01);
		let before = f.desde;
		for (let ms = 0; ms <= f.ms + 50; ms += 50) {
			const a = brakingAngle(f, ms);
			expect(a).toBeGreaterThanOrEqual(before);
			expect(a).toBeLessThanOrEqual(f.objetivo);
			before = a;
		}
		expect(brakingAngle(f, f.ms)).toBe(f.objetivo);
	});

	it("tarda lo que se ve bien, ni un parpadeo ni una espera larga", () => {
		for (let winner = 0; winner < 10; winner++) {
			const { ms } = braking(33, winner, 10, 0.2);
			expect(ms).toBeGreaterThan(1500);
			expect(ms).toBeLessThan(4000);
		}
	});

	it("el trazado de un sector empieza en el centro y se cierra", () => {
		expect(sectorPath(0, 2, 100)).toBe("M0 0 L0.000 -100.000 A100 100 0 0 1 0.000 100.000 Z");
	});

	it("recorta los nombres sin partir un emoji y teniendo en cuenta las letras anchas", () => {
		expect(truncateName("Ana", 6)).toBe("Ana");
		const length = truncateName("Bartolomeu de Gusmão", 6);
		expect(length.endsWith("…")).toBe(true);
		expect(length.length).toBeLessThan(13);
		// Las de japonés ocupan el doble: caben menos.
		expect(truncateName("ああああああああ", 4).length).toBeLessThan(6);
		const emoji = truncateName("😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀", 3);
		expect(emoji.endsWith("…")).toBe(true);
		expect(Array.from(emoji).every((c) => c === "😀" || c === "…")).toBe(true);
	});

	const view = (n: number, turnNumber: number, decidedIds: number[] = []) =>
		({
			jugadores: Array.from({ length: n }),
			general: {
				turno: { numero: turnNumber },
				mulligan: turnNumber === 0 ? { decididos: decidedIds } : null,
			},
		}) as unknown as Pick<TableView, "jugadores" | "general">;

	it("solo se sortea en una partida de varios sin empezar", () => {
		expect(isGameNotStarted(view(2, 0))).toBe(true);
		expect(isGameNotStarted(view(1, 0))).toBe(false);
		// Retomar o volver: ya se decidió quién empezó.
		expect(isGameNotStarted(view(2, 3))).toBe(false);
		expect(isGameNotStarted(view(2, 0, [1]))).toBe(false);
	});
});

describe("el estado de la ruleta", () => {
	const sectors = [
		{ id: 0, nombre: "Ana", color: "#f00" },
		{ id: 1, nombre: "Bea", color: "#00f" },
	];

	it("con menos de dos jugadores no hay nada que sortear", () => {
		startSpin(sectors.slice(0, 1));
		expect(useRoulette.getState().giro).toBeNull();
	});

	it("apagada en Ajustes no sale, ni al preparar la mesa ni con la vista", () => {
		const v = {
			jugadores: sectors,
			general: { turno: { numero: 0 }, mulligan: { decididos: [] } },
		} as unknown as Pick<TableView, "jugadores" | "general">;
		expect(needsRoulette(v)).toBe(true);
		useUi.getState().setMesa({ ruletaEmpieza: false });
		expect(needsRoulette(v)).toBe(false);
		startSpin(sectors);
		expect(useRoulette.getState().giro).toBeNull();
		useUi.getState().setMesa({ ruletaEmpieza: true });
	});

	it("girar y parar acaban quitándose y no se queda nada esperando", async () => {
		startSpin(sectors);
		const g = useRoulette.getState().giro;
		expect(g?.parada).toBeNull();
		// La vista trae los nombres de verdad: mandan esos.
		const done = stop(1, [sectors[0], { ...sectors[1], nombre: "Beatriz" }], true);
		const braking = useRoulette.getState().giro;
		expect(braking?.parada?.ganador).toBe(1);
		expect(braking?.sectores[1].nombre).toBe("Beatriz");
		// Cerrar antes de tiempo (un fallo, salir) no deja la mesa sin abrir.
		close();
		await done;
		expect(useRoulette.getState().giro).toBeNull();
	});

	it("el ángulo no salta al empezar a frenar", () => {
		startSpin(sectors);
		const spin = useRoulette.getState().giro;
		if (!spin) throw new Error("no gira");
		const now = spin.inicio + 1000;
		expect(angleOf(spin, now)).toBeCloseTo(SPIN_SPEED);
		const f = braking(angleOf(spin, now), 0, 2, 0.5);
		const withStop = { ...spin, parada: { ganador: 0, mio: false, empieza: now, frenado: f } };
		expect(angleOf(withStop, now)).toBeCloseTo(SPIN_SPEED);
		close();
	});
});
