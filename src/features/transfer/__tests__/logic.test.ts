import { describe, expect, it } from "vitest";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { ReviewedDeck } from "@/bindings/ReviewedDeck";
import {
	anythingLeft,
	canRespond,
	countdown,
	errorText,
	formatBytes,
	formatDigits,
	initialChoices,
	isReceiverBusy,
	isSenderBusy,
	looksLikeDeckCode,
	optionsFor,
	packageSize,
	percent,
	replacedDecks,
	toDecisions,
	unresolvedConflicts,
} from "../logic";

function makeDeck(name: string, proxies: boolean, conflict = false): ReviewedDeck {
	return {
		deck: {
			nombre: name,
			cartas: 60,
			proxies,
			tamano: 1000,
			tamanoOriginales: 100,
			linaje: "l",
			actualizado: 5,
			portada: null,
			optimizado: false,
		},
		conflicto: conflict
			? { deckId: "local", nombre: name, actualizado: 3, masReciente: "llega" }
			: null,
	};
}

describe("choosing what to receive", () => {
	const offer = [makeDeck("A", true), makeDeck("B", true, true), makeDeck("C", false)];

	it("starts with everything accepted and the existing ones unresolved", () => {
		const e = initialChoices(offer);
		expect(e.every((x) => x.eleccion === "conProxies" && x.resolucion === null)).toBe(true);
		expect(unresolvedConflicts(offer, e)).toEqual([1]);
		expect(canRespond(offer, e)).toBe(false);
	});

	it("you can go on after resolving or saying no to that deck", () => {
		const e = initialChoices(offer);
		e[1] = { eleccion: "conProxies", resolucion: "reemplazar" };
		expect(canRespond(offer, e)).toBe(true);
		const f = initialChoices(offer);
		f[1] = { eleccion: "no", resolucion: null };
		expect(canRespond(offer, f)).toBe(true);
	});

	it("sends the resolution only of those that exist and are accepted", () => {
		const e = initialChoices(offer);
		e[0] = { eleccion: "soloOriginales", resolucion: "guardarLosDos" };
		e[1] = { eleccion: "conProxies", resolucion: "guardarLosDos" };
		e[2] = { eleccion: "no", resolucion: "reemplazar" };
		expect(toDecisions(offer, e)).toEqual([
			{ indice: 0, eleccion: "soloOriginales", resolucion: null },
			{ indice: 1, eleccion: "conProxies", resolucion: "guardarLosDos" },
			{ indice: 2, eleccion: "no", resolucion: null },
		]);
		expect(anythingLeft(e)).toBe(true);
		expect(anythingLeft([{ eleccion: "no", resolucion: null }])).toBe(false);
	});

	it("says which decks here are replaced", () => {
		const e = initialChoices(offer);
		expect(replacedDecks(offer, e)).toEqual([]);
		e[1] = { eleccion: "conProxies", resolucion: "reemplazar" };
		e[0] = { eleccion: "conProxies", resolucion: "reemplazar" };
		expect(replacedDecks(offer, e)).toEqual(["local"]);
		e[1] = { eleccion: "no", resolucion: "reemplazar" };
		expect(replacedDecks(offer, e)).toEqual([]);
	});

	it("“originals only” is offered only if the deck has proxies", () => {
		expect(optionsFor(offer[0])).toEqual(["conProxies", "soloOriginales", "no"]);
		expect(optionsFor(offer[2])).toEqual(["conProxies", "no"]);
	});
});

describe("texts and figures", () => {
	it("weighs in the right unit", () => {
		expect(formatBytes(500)).toBe("500 B");
		expect(formatBytes(340 * 1024)).toBe("340 KB");
		expect(formatBytes(1.5 * 1024 * 1024, "en")).toBe("1.5 MB");
		expect(formatBytes(120 * 1024 * 1024)).toBe("120 MB");
		expect(formatBytes(3 * 1024 * 1024 * 1024, "en")).toBe("3 GB");
	});

	it("groups the 8-digit code and the countdown does not go below zero", () => {
		expect(formatDigits("01234567")).toBe("0123 4567");
		expect(formatDigits("12")).toBe("12");
		expect(countdown(300_000, 0)).toBe("5:00");
		expect(countdown(300_000, 268_000)).toBe("0:32");
		expect(countdown(1000, 5000)).toBe("0:00");
	});

	it("the percentage adds the finished decks and the progress of the current one", () => {
		expect(percent(null)).toBe(0);
		const p = (doneCount: number, total: number, dh: number, dt: number) => ({
			indice: 0,
			nombre: "x",
			hechos: doneCount,
			total,
			decksHechos: dh,
			decksTotal: dt,
		});
		expect(percent(p(50, 100, 1, 2))).toBe(75);
		expect(percent(p(0, 0, 0, 0))).toBe(0);
		expect(percent(p(100, 100, 2, 2))).toBe(100);
	});

	it("knows when closing the screen would cancel something", () => {
		const r = (phase: ReceiverState["fase"]) => ({ fase: phase }) as ReceiverState;
		expect(isReceiverBusy(r("esperando"))).toBe(false);
		expect(isReceiverBusy(r("oferta"))).toBe(true);
		expect(isReceiverBusy(r("terminado"))).toBe(false);
		expect(isReceiverBusy(null)).toBe(false);
		expect(isSenderBusy(null)).toBe(false);
	});

	it("recognizes a deck code pasted with spaces and line breaks", () => {
		expect(looksLikeDeckCode("  PBD1-abc\n def")).toBe(true);
		expect(looksLikeDeckCode("PB1-abc")).toBe(false);
	});

	it("an error with its reason shows its text and, otherwise, the general one", () => {
		const t = (es: string) => es;
		const general = () => "GENERAL";
		expect(
			errorText({ code: "InvalidInput", params: { motivo: "codigo_de_partida" } }, t, general),
		).toContain("PBD1-");
		expect(errorText({ code: "Network", params: { motivo: "raro" } }, t, general)).toBe("GENERAL");
		expect(errorText(new Error("x"), t, general)).toBe("GENERAL");
	});
});

describe("packageSize", () => {
	const info = { proxies: true, tamano: 500, tamanoOptimizado: 120, tamanoOriginales: 30 };
	it("gives what it weighs in each mode", () => {
		expect(packageSize(info, "original")).toBe(500);
		expect(packageSize(info, "optimizado")).toBe(120);
		expect(packageSize(info, "sinProxies")).toBe(30);
		expect(packageSize(undefined, "original")).toBe(0);
	});
});
