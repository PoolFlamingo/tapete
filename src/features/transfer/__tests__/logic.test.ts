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
			name: name,
			cards: 60,
			proxies,
			size: 1000,
			originalsSize: 100,
			lineage: "l",
			updatedAt: 5,
			cover: null,
			optimized: false,
		},
		conflict: conflict ? { deckId: "local", name: name, updatedAt: 3, newer: "incoming" } : null,
	};
}

describe("choosing what to receive", () => {
	const offer = [makeDeck("A", true), makeDeck("B", true, true), makeDeck("C", false)];

	it("starts with everything accepted and the existing ones unresolved", () => {
		const e = initialChoices(offer);
		expect(e.every((x) => x.choice === "withProxies" && x.resolution === null)).toBe(true);
		expect(unresolvedConflicts(offer, e)).toEqual([1]);
		expect(canRespond(offer, e)).toBe(false);
	});

	it("you can go on after resolving or saying no to that deck", () => {
		const e = initialChoices(offer);
		e[1] = { choice: "withProxies", resolution: "replace" };
		expect(canRespond(offer, e)).toBe(true);
		const f = initialChoices(offer);
		f[1] = { choice: "no", resolution: null };
		expect(canRespond(offer, f)).toBe(true);
	});

	it("sends the resolution only of those that exist and are accepted", () => {
		const e = initialChoices(offer);
		e[0] = { choice: "originalsOnly", resolution: "keepBoth" };
		e[1] = { choice: "withProxies", resolution: "keepBoth" };
		e[2] = { choice: "no", resolution: "replace" };
		expect(toDecisions(offer, e)).toEqual([
			{ index: 0, choice: "originalsOnly", resolution: null },
			{ index: 1, choice: "withProxies", resolution: "keepBoth" },
			{ index: 2, choice: "no", resolution: null },
		]);
		expect(anythingLeft(e)).toBe(true);
		expect(anythingLeft([{ choice: "no", resolution: null }])).toBe(false);
	});

	it("says which decks here are replaced", () => {
		const e = initialChoices(offer);
		expect(replacedDecks(offer, e)).toEqual([]);
		e[1] = { choice: "withProxies", resolution: "replace" };
		e[0] = { choice: "withProxies", resolution: "replace" };
		expect(replacedDecks(offer, e)).toEqual(["local"]);
		e[1] = { choice: "no", resolution: "replace" };
		expect(replacedDecks(offer, e)).toEqual([]);
	});

	it("“originals only” is offered only if the deck has proxies", () => {
		expect(optionsFor(offer[0])).toEqual(["withProxies", "originalsOnly", "no"]);
		expect(optionsFor(offer[2])).toEqual(["withProxies", "no"]);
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
			index: 0,
			name: "x",
			doneCount: doneCount,
			total,
			decksDone: dh,
			decksTotal: dt,
		});
		expect(percent(p(50, 100, 1, 2))).toBe(75);
		expect(percent(p(0, 0, 0, 0))).toBe(0);
		expect(percent(p(100, 100, 2, 2))).toBe(100);
	});

	it("knows when closing the screen would cancel something", () => {
		const r = (phase: ReceiverState["phase"]) => ({ phase: phase }) as ReceiverState;
		expect(isReceiverBusy(r("waiting"))).toBe(false);
		expect(isReceiverBusy(r("offer"))).toBe(true);
		expect(isReceiverBusy(r("finished"))).toBe(false);
		expect(isReceiverBusy(null)).toBe(false);
		expect(isSenderBusy(null)).toBe(false);
	});

	it("recognizes a deck code pasted with spaces and line breaks", () => {
		expect(looksLikeDeckCode("  TPD1-abc\n def")).toBe(true);
		expect(looksLikeDeckCode("PBD1-abc")).toBe(true);
		expect(looksLikeDeckCode("TP1-abc")).toBe(false);
	});

	it("an error with its reason shows its text and, otherwise, the general one", () => {
		const t = (es: string) => es;
		const general = () => "GENERAL";
		expect(
			errorText({ code: "InvalidInput", params: { reason: "game_code" } }, t, general),
		).toContain("TPD1-");
		expect(errorText({ code: "Network", params: { reason: "raro" } }, t, general)).toBe("GENERAL");
		expect(errorText(new Error("x"), t, general)).toBe("GENERAL");
	});
});

describe("packageSize", () => {
	const info = { proxies: true, size: 500, optimizedSize: 120, originalsSize: 30 };
	it("gives what it weighs in each mode", () => {
		expect(packageSize(info, "original")).toBe(500);
		expect(packageSize(info, "optimized")).toBe(120);
		expect(packageSize(info, "withoutProxies")).toBe(30);
		expect(packageSize(undefined, "original")).toBe(0);
	});
});
