import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { ResolveResult } from "@/bindings/ResolveResult";

/** Fake Rust events: `on` subscribes and `emit` dispatches. */
const bus = vi.hoisted(() => {
	const listeners = new Map<string, Set<(p: unknown) => void>>();
	return {
		oyentes: listeners,
		emit(ev: string, p: unknown) {
			for (const f of listeners.get(ev) ?? []) f(p);
		},
	};
});

vi.mock("@/lib/ipc", () => ({
	call: vi.fn(),
	on: vi.fn(async (ev: string, f: (p: unknown) => void) => {
		const s = bus.oyentes.get(ev) ?? new Set();
		s.add(f);
		bus.oyentes.set(ev, s);
		return () => s.delete(f);
	}),
}));
vi.mock("@/lib/dialogs", () => ({
	openForImport: vi.fn(),
	remember: vi.fn(),
	saveForExport: vi.fn(),
}));

import { emptySlots } from "@/lib/deck-ops";
import { openForImport, remember } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { setExperimental } from "@/stores/experimental-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";
import {
	addCustomImages,
	cancelJob,
	chooseImages,
	genericCardBack,
	loadList,
	reapplyLanguage,
	resolveDecklist,
	sharpenImages,
	uploadCardBack,
	uploadCustomCards,
} from "../actions";

const t = (es: string, p?: Record<string, string | number>) =>
	es.replace(/\{(\w+)\}/g, (_, k) => String(p?.[k]));

const img = (c: string): FaceImage => ({
	blob: c.repeat(64),
	width: 1,
	height: 1,
	origin: "upload",
});

function makeCard(id: string, name = id, extra: Partial<DeckCard> = {}): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: { kind: "scryfall", scryfallId: `s-${id}` },
		front: img("a"),
		meta: { ...b.meta, name: name },
		...extra,
	};
}

function loadCards(cards: DeckCard[]) {
	const deck: Deck = {
		id: "d",
		name: "t",
		decklistText: "",
		cards,
		settings: {} as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
	useDeck.getState().load(deck);
	useUi.getState().select([], null);
	useUi.getState().announce(null);
}
const ids = () => useDeck.getState().deck?.cards.map((c) => c.id);
const latest = () => useUi.getState().lastAction;

type Args = Record<string, unknown>;
type JobEnd = { result: ResolveResult | null; error: unknown };
type Responses = { [cmd: string]: ((args: Args) => unknown) | JobEnd | undefined; end?: JobEnd };

/**
 * Fake Rust. `resolve_decklist` returns id 7 and, on the next turn of the loop, sends the phases
 * and the end with `end`.
 */
function rust(r: Responses) {
	vi.mocked(call).mockImplementation((async (cmd: string, args: Args) => {
		if (cmd === "resolve_decklist" && r.end) {
			const finished = r.end;
			setTimeout(() => {
				for (const phase of ["lookup", "images"])
					bus.emit("resolve://progress", { jobId: 7, progress: { phase, done: 1, total: 2 } });
				bus.emit("resolve://done", { jobId: 7, ...finished });
			}, 0);
			return 7;
		}
		// What was not found is noted apart from the deck; the test that cares looks at the calls.
		if (cmd === "deck_missing_note") return null;
		const f = r[cmd];
		if (typeof f !== "function") throw new Error(`unexpected command: ${cmd}`);
		return f(args);
	}) as never);
}

const list = (n: number) => ({ lines: [], cardCount: n, invalidCount: 0 });
const result = (cards: DeckCard[], notFound: string[] = []): ResolveResult => ({
	cards,
	unresolved: notFound.map((name, i) => ({ lineNo: i + 1, name, reason: "notFound" })),
});

beforeEach(() => {
	bus.oyentes.clear();
	useJob.getState().finish();
	useUi.setState({ lang: "en", imagePolicy: "withImage", addTokens: false });
	// Opening a deck asks whether it is experimental.
	rust({ deck_experimental_get: () => false });
	loadCards([makeCard("x"), makeCard("y")]);
	vi.mocked(call).mockReset();
});

describe("resolve", () => {
	it("sends the panel preferences and returns the result", async () => {
		useUi.setState({ lang: "es", imagePolicy: "withImage", addTokens: true });
		const r = result([makeCard("a")]);
		rust({ end: { result: r, error: null } });
		await expect(resolveDecklist(list(1), t)).resolves.toEqual(r);
		const [cmd, args] = vi.mocked(call).mock.calls[0];
		expect(cmd).toBe("resolve_decklist");
		expect((args as Args).options).toEqual({
			lang: "es",
			imagePolicy: "withImage",
			addTokens: true,
		});
	});

	it("the options can remove the tokens even if the panel asks for them", async () => {
		useUi.setState({ addTokens: true });
		rust({ end: { result: result([]), error: null } });
		await resolveDecklist(list(1), t, { addTokens: false });
		const args = vi.mocked(call).mock.calls[0][1] as { options: { addTokens: boolean } };
		expect(args.options.addTokens).toBe(false);
	});

	it("tracks the running job with its phases and closes it when done", async () => {
		const phases: (string | undefined)[] = [];
		const unlisten = useJob.subscribe((s) => phases.push(s.current?.phase));
		rust({ end: { result: result([]), error: null } });
		const r = resolveDecklist(list(1), t);
		expect(useJob.getState().current?.kind).toBe("resolve");
		await r;
		unlisten();
		expect(phases).toContain("Looking up cards…");
		expect(phases).toContain("Downloading images…");
		expect(useJob.getState().current).toBeNull();
	});

	it("with another job running it fails with Busy and does not overwrite it", async () => {
		useJob.getState().start("export", "x");
		await expect(resolveDecklist(list(1), t)).rejects.toEqual({ code: "Busy", params: {} });
		expect(useJob.getState().current?.kind).toBe("export");
		expect(call).not.toHaveBeenCalled();
	});

	it("cancelled returns null", async () => {
		rust({ end: { result: null, error: { code: "Cancelled", params: {} } } });
		await expect(resolveDecklist(list(1), t)).resolves.toBeNull();
		expect(useJob.getState().current).toBeNull();
	});

	it("any other error is thrown and the job is closed anyway", async () => {
		rust({ end: { result: null, error: { code: "Network", params: {} } } });
		await expect(resolveDecklist(list(1), t)).rejects.toEqual({ code: "Network", params: {} });
		expect(useJob.getState().current).toBeNull();
	});

	it("if Rust never gets to start it, the job is closed", async () => {
		rust({});
		await expect(resolveDecklist(list(1), t)).rejects.toThrow();
		expect(useJob.getState().current).toBeNull();
	});
});

describe("loadList", () => {
	it("a list with no cards says so and resolves nothing", async () => {
		rust({ parse_decklist: () => list(0) });
		await expect(loadList("// nada", "replace", t)).resolves.toBeNull();
		expect(latest()).toBe("The list has no cards");
		expect(vi.mocked(call).mock.calls.map((c) => c[0])).toEqual(["parse_decklist"]);
	});

	it("“Load list” replaces the cards and clears the selection", async () => {
		useUi.getState().select(["x"], "x");
		rust({
			parse_decklist: () => list(2),
			end: { result: result([makeCard("a"), makeCard("b")]), error: null },
		});
		await expect(loadList("2 Sol Ring", "replace", t)).resolves.toBeNull();
		expect(ids()).toEqual(["a", "b"]);
		expect(useUi.getState().selection).toEqual([]);
		expect(latest()).toBe("2 cards loaded");
		// It is undone in one go.
		useDeck.getState().undo();
		expect(ids()).toEqual(["x", "y"]);
	});

	it("“+ Add” puts them at the end", async () => {
		rust({ parse_decklist: () => list(1), end: { result: result([makeCard("a")]), error: null } });
		await loadList("Sol Ring", "add", t);
		expect(ids()).toEqual(["x", "y", "a"]);
		expect(latest()).toBe("1 cards added");
	});

	it("warns about the ones not found (five names and the rest counted)", async () => {
		const names = ["A", "B", "C", "D", "E", "F", "G"];
		rust({ parse_decklist: () => list(8), end: { result: result([], names), error: null } });
		await expect(loadList("…", "add", t)).resolves.toBe("Not found: A, B, C, D, E (+2)");
	});

	it("in an experimental deck, what was not found goes in as proxies and only the rest is noted", async () => {
		const line = (lineNo: number, name: string, qty: number, section: string) => ({
			lineNo,
			name,
			qty,
			section,
			kind: "card",
			included: true,
		});
		const read = {
			...list(4),
			lines: [
				line(1, "Hanno", 1, "commander"),
				line(2, "Sol Ring", 1, "main"),
				line(3, "Bala", 2, "main"),
				line(4, "Otra", 1, "maybeboard"),
			],
		} as never;
		const unresolved = ["Hanno", null, "Bala", "Otra"].flatMap((name, i) =>
			name
				? {
						lineNo: i + 1,
						name,
						reason: "notFound",
					}
				: [],
		);
		const asked = vi.fn((args: Args) => {
			void args;
			return [makeCard("p1"), makeCard("p2"), makeCard("p3")];
		});
		rust({
			deck_experimental_set: () => null,
			own_cards_from_list: asked,
			parse_decklist: () => read,
			end: { result: { cards: [makeCard("a")], unresolved } as never, error: null },
		});
		await setExperimental(["d"], true);
		vi.mocked(call).mockClear();
		const notice = await loadList("…", "replace", t);
		await setExperimental(["d"], false);
		expect(ids()).toEqual(["p1", "a", "p2", "p3"]);
		expect(asked.mock.calls[0]?.[0].names).toEqual([
			{ name: "Hanno", copies: 1 },
			{ name: "Bala", copies: 2 },
		]);
		const noted = vi.mocked(call).mock.calls.find((c) => c[0] === "deck_missing_note")?.[1];
		expect(noted).toMatchObject({
			lines: [{ name: "Otra", qty: 1, section: "maybeboard" }],
			replace: true,
		});
		expect(notice).toBe("Not found, added as proxies to fill in: Hanno, Bala. Not found: Otra");
	});

	it("a card with its data already written goes on as it was when the list is loaded again", async () => {
		const written = (id: string, name: string, typeLine: string) => ({
			...makeCard(id),
			source: { kind: "custom" },
			meta: { ...makeCard(id).meta, name },
			ownData: { faces: [{ name, typeLine: { es: typeLine, en: typeLine } }] },
		});
		const has = [written("h", "Hanno", "Creature"), written("b", "Bala", "")] as never[];
		const line = (lineNo: number, name: string, qty: number) => ({
			lineNo,
			name,
			qty,
			section: "main",
			kind: "card",
			included: true,
		});
		const read = { ...list(4), lines: [line(1, "hanno", 1), line(2, "Bala", 2), line(3, "C", 1)] };
		const unresolved = read.lines.map((l) => ({ ...l, reason: "notFound" }));
		const asked = vi.fn((args: Args) => {
			void args;
			return [makeCard("new")];
		});
		rust({
			deck_experimental_set: () => null,
			own_cards_from_list: asked,
			parse_decklist: () => read as never,
			end: { result: { cards: [], unresolved } as never, error: null },
		});
		await setExperimental(["d"], true);
		useDeck.getState().setCards(() => has);
		const notice = await loadList("…", "replace", t);
		// The same cards; a copy more than there were is another one like it.
		const now = useDeck.getState().deck?.cards ?? [];
		expect(now.map((c) => c.meta.name)).toEqual([
			"Hanno",
			"Bala",
			"Bala",
			makeCard("new").meta.name,
		]);
		expect([now[0]?.id, now[1]?.id, now[3]?.id]).toEqual(["h", "b", "new"]);
		expect(new Set(now.map((c) => c.id)).size).toBe(4);
		expect(asked.mock.calls[0]?.[0].names).toEqual([{ name: "C", copies: 1 }]);
		// Only what is still to be filled in is told.
		expect(notice).toBe("Not found, added as proxies to fill in: Bala, C");
		// Adding makes copies, and does not need the deck to be experimental any more.
		await setExperimental(["d"], false);
		useDeck.getState().setCards(() => has);
		await loadList("…", "add", t);
		const added = useDeck.getState().deck?.cards ?? [];
		expect(added.map((c) => c.meta.name)).toEqual(["Hanno", "Bala", "Hanno", "Bala", "Bala"]);
		expect(new Set(added.map((c) => c.id)).size).toBe(5);
	});

	it("notes what was not found, with its copies and section, apart from the deck", async () => {
		const noted = () =>
			vi
				.mocked(call)
				.mock.calls.filter((c) => c[0] === "deck_missing_note")
				.map((c) => c[1]);
		const line = (lineNo: number, name: string, qty: number, section: string) => ({
			lineNo,
			name,
			qty,
			section,
		});
		const read = {
			...list(3),
			lines: [
				line(1, "A", 1, "commander"),
				line(2, "Sol Ring", 1, "main"),
				line(3, "B", 2, "main"),
			],
		} as never;
		const unresolved = [
			{ lineNo: 1, name: "A", reason: "notFound" },
			{ lineNo: 3, name: "B", reason: "notFound" },
		];
		rust({
			parse_decklist: () => read,
			end: { result: { cards: [makeCard("a")], unresolved } as never, error: null },
		});
		await loadList("…", "add", t);
		expect(noted()).toEqual([
			{
				deck: useDeck.getState().deck?.id,
				lines: [
					{ name: "A", qty: 1, section: "commander" },
					{ name: "B", qty: 2, section: "main" },
				],
				replace: false,
			},
		]);
		// Loading a list where everything is found forgets the earlier ones; adding does not.
		rust({ parse_decklist: () => list(1), end: { result: result([makeCard("a")]), error: null } });
		await loadList("Sol Ring", "add", t);
		expect(noted()).toHaveLength(1);
		await loadList("Sol Ring", "replace", t);
		expect(noted().at(-1)).toMatchObject({ lines: [], replace: true });
	});

	it("with exactly five not found it does not add the “+”", async () => {
		const names = ["A", "B", "C", "D", "E"];
		rust({ parse_decklist: () => list(5), end: { result: result([], names), error: null } });
		await expect(loadList("…", "add", t)).resolves.toBe("Not found: A, B, C, D, E");
	});

	it("cancelled changes nothing", async () => {
		rust({
			parse_decklist: () => list(1),
			end: { result: null, error: { code: "Cancelled", params: {} } },
		});
		await expect(loadList("Sol Ring", "replace", t)).resolves.toBeNull();
		expect(ids()).toEqual(["x", "y"]);
		expect(latest()).toBe("Cancelled: nothing was changed");
		expect(useDeck.getState().past).toHaveLength(0);
	});
});

describe("sharpenImages", () => {
	const lowres = (id: string, extra: Partial<DeckCard> = {}) =>
		makeCard(id, id, {
			meta: { ...makeCard("z").meta, name: id, imageStatus: "lowres" },
			...extra,
		});
	const done = (cards: object[], error: object | null = null) =>
		vi.mocked(call).mockImplementation((async (cmd: string) => {
			if (cmd !== "cards_sharpen") throw new Error(`unexpected command: ${cmd}`);
			setTimeout(() => bus.emit("sharpen://done", { jobId: 7, cards, error }), 0);
			return 7;
		}) as never);
	const cardsNow = () => useDeck.getState().deck?.cards ?? [];

	it("changes only the image of the blurry ones, whatever else they have", async () => {
		loadCards([
			lowres("a", { locked: true, mark: "optional" }),
			lowres("b", { source: { kind: "scryfall", scryfallId: "s-a" } }),
			makeCard("good"),
			lowres("own", { source: { kind: "custom" } }),
		]);
		const before = cardsNow();
		done([{ scryfallId: "s-a", front: img("f"), back: null, imageStatus: "gatherer" }]);
		await expect(sharpenImages(t)).resolves.toBeNull();
		expect(vi.mocked(call).mock.calls[0][1]).toEqual({ ids: ["s-a"] });
		const [a, b, good, own] = cardsNow();
		expect(a).toEqual({
			...before[0],
			front: img("f"),
			meta: { ...before[0].meta, imageStatus: "gatherer", highres: true },
		});
		expect(b.front).toEqual(img("f"));
		expect([good, own]).toEqual([before[2], before[3]]);
		expect(latest()).toBe("2 cards now have a sharp image");
		expect(useJob.getState().current).toBeNull();
	});

	it("says when there is none, and that one was already sharp keeps its image", async () => {
		loadCards([lowres("a")]);
		done([]);
		await expect(sharpenImages(t)).resolves.toBe("There is no sharper image of those cards");
		done([{ scryfallId: "s-a", front: null, back: null, imageStatus: "sharp" }]);
		await sharpenImages(t);
		expect(cardsNow()[0].front).toEqual(img("a"));
		expect(cardsNow()[0].meta.imageStatus).toBe("sharp");
	});

	it("does nothing without blurry cards, and lets a failure through", async () => {
		await expect(sharpenImages(t)).resolves.toBeNull();
		expect(call).not.toHaveBeenCalled();
		loadCards([lowres("a")]);
		done([], { code: "Network", params: {} });
		await expect(sharpenImages(t)).rejects.toMatchObject({ code: "Network" });
		expect(useJob.getState().current).toBeNull();
	});
});

describe("reapplyLanguage", () => {
	it("with no unpinned Scryfall cards it says so and does not call Rust", async () => {
		loadCards([
			makeCard("a", "A", { locked: true }),
			makeCard("p", "P", { source: { kind: "custom" } }),
		]);
		await expect(reapplyLanguage(t)).resolves.toBeNull();
		expect(latest()).toBe("There are no unlocked Scryfall cards");
		expect(call).not.toHaveBeenCalled();
	});

	it("requests the unpinned ones again, without tokens, and keeps id and pinned state", async () => {
		loadCards([
			makeCard("a", "Uno"),
			makeCard("b", "Dos", { locked: true }),
			makeCard("c", "Tres"),
		]);
		const only = makeCard("n1", "Uno ES", {
			meta: { ...makeCard("z").meta, name: "Uno ES", lang: "es" },
		});
		const third = makeCard("n3", "Tres ES");
		rust({ end: { result: result([only, third]), error: null } });
		await reapplyLanguage(t);
		const args = vi.mocked(call).mock.calls[0][1] as {
			list: { cardCount: number };
			options: { addTokens: boolean };
		};
		expect(args.options.addTokens).toBe(false);
		expect(args.list.cardCount).toBe(2);
		const cs = useDeck.getState().deck?.cards ?? [];
		expect(cs.map((c) => [c.id, c.meta.name])).toEqual([
			["a", "Uno ES"],
			["b", "Dos"],
			["c", "Tres ES"],
		]);
		expect(latest()).toBe("Language reapplied to 2 cards");
	});

	it("cancelled touches nothing", async () => {
		rust({ end: { result: null, error: { code: "Cancelled", params: {} } } });
		await expect(reapplyLanguage(t)).resolves.toBeNull();
		expect(useDeck.getState().past).toHaveLength(0);
	});

	it("with no deck it does nothing", async () => {
		useDeck.setState({ deck: null });
		await expect(reapplyLanguage(t)).resolves.toBeNull();
	});
});

describe("cancelJob", () => {
	beforeEach(() => vi.mocked(call).mockResolvedValue(true as never));

	it("with no job, or no id yet, it does nothing", () => {
		cancelJob();
		useJob.getState().start("resolve", "x");
		cancelJob();
		expect(call).not.toHaveBeenCalled();
	});

	it("cancels with the command for its kind", () => {
		useJob.getState().start("resolve", "x");
		useJob.getState().setId(3);
		cancelJob();
		expect(call).toHaveBeenLastCalledWith("job_cancel", { jobId: 3 });
		useJob.getState().start("export", "x");
		useJob.getState().setId(4);
		cancelJob();
		expect(call).toHaveBeenLastCalledWith("export_cancel", { jobId: 4 });
	});
});

describe("custom images and backs", () => {
	it("chooseImages: cancelling or picking nothing gives null", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(null);
		await expect(chooseImages(t)).resolves.toBeNull();
		vi.mocked(openForImport).mockResolvedValueOnce([]);
		await expect(chooseImages(t)).resolves.toBeNull();
		expect(call).not.toHaveBeenCalled();
	});

	it("chooseImages: asks for images (one or several) and puts them in the store", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/b.png"]);
		rust({ blob_import_files: () => [img("b")] });
		const r = await chooseImages(t, false);
		expect(r).toEqual({ paths: ["/a/b.png"], images: [img("b")] });
		const options = vi.mocked(openForImport).mock.calls[0][0];
		expect(options.multiple).toBe(false);
		expect(options.filters?.[0].extensions).toEqual(["png", "jpg", "jpeg", "webp"]);
	});

	it("addCustomImages: remembers the folder, names by the file and inserts where told", async () => {
		rust({ blob_import_files: (a) => (a.paths as string[]).map((_, i) => img(String(i))) });
		await addCustomImages(["/fotos/Mi Carta.final.png", "C:\\x\\otra.jpg"], t, 1);
		expect(remember).toHaveBeenCalledWith("import", "/fotos/Mi Carta.final.png");
		const cs = useDeck.getState().deck?.cards ?? [];
		expect(cs.map((c) => c.meta.name)).toEqual(["x", "Mi Carta.final", "otra", "y"]);
		expect(cs[1].source).toEqual({ kind: "custom" });
		expect(cs[1].front).toEqual(img("0"));
		expect(latest()).toBe("2 custom images added");
	});

	it("addCustomImages with no paths remembers nothing", async () => {
		rust({ blob_import_files: () => [] });
		await addCustomImages([], t);
		expect(remember).not.toHaveBeenCalled();
		expect(ids()).toEqual(["x", "y"]);
	});

	it("uploadCustomCards puts them at the end; cancelling changes nothing", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(null);
		await uploadCustomCards(t);
		expect(useDeck.getState().past).toHaveLength(0);
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/uno.webp"]);
		rust({ blob_import_files: () => [img("c")] });
		await uploadCustomCards(t);
		expect(useDeck.getState().deck?.cards.at(-1)?.meta.name).toBe("uno");
		expect(latest()).toBe("1 custom images added");
	});

	it("uploadCardBack: the first image becomes the deck's back", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/dorso.png"]);
		rust({ blob_import_files: () => [img("d")] });
		await uploadCardBack(t);
		expect(useDeck.getState().deck?.defaultBack).toEqual(img("d"));
		expect(latest()).toBe("Deck back changed");
	});

	it("uploadCardBack: if the store returns no image, nothing changes", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/roto.png"]);
		rust({ blob_import_files: () => [] });
		await uploadCardBack(t);
		expect(useDeck.getState().deck?.defaultBack).toBeNull();
		expect(useDeck.getState().past).toHaveLength(0);
	});

	it("genericCardBack: sets the app's one and it can be undone", async () => {
		rust({ blob_generic_back: () => img("g") });
		await genericCardBack(t);
		expect(useDeck.getState().deck?.defaultBack).toEqual(img("g"));
		expect(latest()).toBe("Generic back restored");
		useDeck.getState().undo();
		expect(useDeck.getState().deck?.defaultBack).toBeNull();
	});
});
