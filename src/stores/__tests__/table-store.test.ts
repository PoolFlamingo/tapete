import { beforeEach, describe, expect, it } from "vitest";
import type { Event } from "@/bindings/Event";
import type { TableView } from "@/bindings/TableView";
import type { ViewPatch } from "@/bindings/ViewPatch";
import { fromView, useTable, withPatch } from "@/stores/table-store";
import data from "./fixtures/table-patches.json";

// A sample game played in Rust (`crates/table_engine/tests/fixtures.rs`): the first view, the
// patches of 60 actions and the final view.
const { initial, patches, final } = data as unknown as {
	initial: TableView;
	patches: ViewPatch[];
	final: TableView;
};

const eventName = (seq: number): Event => ({
	seq,
	actor: { type: "table" },
	tMs: 0,
	change: { type: "action", action: { type: "shuffle" } },
});

describe("table-store", () => {
	beforeEach(() => useTable.getState().close());

	it("the patches on the first view give the final view", () => {
		let m = fromView(initial);
		for (const p of patches) {
			const nextNumber = withPatch(m, p);
			expect(nextNumber).not.toBeNull();
			if (nextNumber) m = nextNumber;
		}
		expect(m).toEqual(fromView(final));
	});

	it("a version jump requests the whole view", () => {
		const m = fromView(initial);
		const p = patches[1];
		expect(withPatch(m, p)).toBeNull();
		useTable.getState().receiveView(initial);
		expect(useTable.getState().receivePatch(p, eventName(p.version))).toBe(false);
		expect(useTable.getState().receivePatch(patches[0], eventName(patches[0].version))).toBe(true);
		expect(useTable.getState().log).toHaveLength(1);
	});

	it("a view with log (undo, restart) replaces the log", () => {
		useTable.getState().receiveView(initial);
		useTable.getState().receivePatch(patches[0], eventName(1));
		expect(useTable.getState().log).toHaveLength(1);
		// Without a log (a version jump) the previous one stays.
		useTable.getState().receiveView(initial);
		expect(useTable.getState().log).toHaveLength(1);
		useTable.getState().receiveView(initial, []);
		expect(useTable.getState().log).toHaveLength(0);
	});

	it("an untouched card is still the same object", () => {
		const m = fromView(initial);
		const p = patches[0];
		const nextNumber = withPatch(m, p);
		const touched = new Set([...p.cards.map((c) => c.id), ...p.removed]);
		const untouched = Object.keys(m.cards)
			.map(Number)
			.find((id) => !touched.has(id));
		if (untouched !== undefined && nextNumber) {
			expect(nextNumber.cards[untouched]).toBe(m.cards[untouched]);
		}
	});

	it("the selection loses the cards that disappear", () => {
		useTable.getState().receiveView(initial);
		const p = patches.find((x) => x.removed.length > 0 && x.version === initial.version + 1);
		if (!p) return;
		useTable.getState().select([p.removed[0]]);
		useTable.getState().receivePatch(p, eventName(p.version));
		expect(useTable.getState().selection).toEqual([]);
	});
});
