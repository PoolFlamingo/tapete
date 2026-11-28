import { describe, expect, it } from "vitest";
import type { GameRow } from "@/bindings/GameRow";
import type { HistoryPlayer } from "@/bindings/HistoryPlayer";
import { EMPTY_FILTER, filterGames, hasFilter, matchesText, winsOf } from "../history-logic";

const player = (
	i: number,
	deck: string,
	list = "",
	placing = 1,
	name = `J${i}`,
): HistoryPlayer => ({
	player: i,
	name: name,
	color: "#fff",
	deckId: deck,
	deck,
	listId: list ? `l-${list}` : "",
	listName: list,
	listCards: list ? 100 : 0,
	placing: placing,
});

const row = (id: string, js: HistoryPlayer[], extra: Partial<GameRow> = {}): GameRow => {
	const theirs = js.filter((j) => j.deckId).map((j) => j.placing);
	const placing = theirs.length === 0 ? 0 : Math.min(...theirs);
	return {
		id,
		finished: 0,
		format: "commander",
		mode: "local",
		players: js,
		winners: [],
		how: "combat",
		note: "",
		rounds: 5,
		durationMs: 1000,
		placing: placing,
		won: placing === 1,
		replayable: false,
		...extra,
	};
};

describe("filterGames", () => {
	const a = row("a", [player(0, "Elfos", "Cien", 1)]);
	const b = row("b", [player(0, "Goblins", "", 3, "Ana")], {
		format: "limited",
		note: "Fue por un Combo",
	});
	const c = row("c", [player(0, "", "", 1)], { placing: 0, won: false });
	const all = [a, b, c];

	it("without a filter keeps everything", () => {
		expect(filterGames(all, EMPTY_FILTER)).toEqual(all);
		expect(hasFilter(EMPTY_FILTER)).toBe(false);
	});

	it("searches deck, list, player and note, ignoring accents and case", () => {
		const q = (text: string) => filterGames(all, { ...EMPTY_FILTER, text: text }).map((x) => x.id);
		expect(q("elfos")).toEqual(["a"]);
		expect(q("CIEN")).toEqual(["a"]);
		expect(q("ana")).toEqual(["b"]);
		expect(q("combo")).toEqual(["b"]);
		expect(q("goblins ana")).toEqual(["b"]);
		expect(q("goblins elfos")).toEqual([]);
		expect(matchesText(a, "  ")).toBe(true);
		expect(hasFilter({ ...EMPTY_FILTER, text: "x" })).toBe(true);
	});

	it("accents do not get in the way", () => {
		const f = row("t", [player(0, "Ént", "Árbol")]);
		expect(matchesText(f, "ent arbol")).toBe(true);
		expect(matchesText(f, "Ént Árbol")).toBe(true);
	});

	it("won and lost; without a deck of your own it is neither", () => {
		const r = (result: "ganadas" | "perdidas") =>
			filterGames(all, { ...EMPTY_FILTER, result: result }).map((x) => x.id);
		expect(r("ganadas")).toEqual(["a"]);
		expect(r("perdidas")).toEqual(["b"]);
	});

	it("by format", () => {
		const r = filterGames(all, { ...EMPTY_FILTER, format: "limited" });
		expect(r.map((x) => x.id)).toEqual(["b"]);
	});

	it("counts wins", () => {
		expect(winsOf(all)).toBe(1);
	});
});
