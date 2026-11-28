import { describe, expect, it } from "vitest";
import type { CardDesign } from "@/bindings/CardDesign";
import { hasSettings, project, updateOnFace, withOwnSettings } from "../per-face";

const base = {
	style: "borderless",
	status: "draft",
	collection: "c1",
	emblem: { kind: "inherit" },
	options: { originalName: "auto", showFlavor: true },
	faces: [{ texts: { es: {}, at: {}, others: {} } }, { texts: { es: {}, at: {}, others: {} } }],
} as unknown as CardDesign;

/** Applies `f` the way the store would: on the current design. */
const apply = (d: CardDesign, face: number, f: (d: CardDesign) => CardDesign) => {
	let r = d;
	updateOnFace((g) => {
		r = g(d);
	}, face)(f);
	return r;
};

describe("style and tweaks per face", () => {
	it("a face without its own tweaks is edited like the card", () => {
		const r = apply(base, 1, (d) => ({ ...d, style: "classic" }));
		expect(r.style).toBe("classic");
		expect(hasSettings(r, 1)).toBe(false);
	});

	it("giving it its own tweaks starts from the card's, and removing them deletes them", () => {
		const d = withOwnSettings({ ...base, style: "extended" }, 1, true);
		expect(d.faces[1]?.settings?.style).toBe("extended");
		expect(d.faces[0]?.settings).toBeUndefined();
		expect(hasSettings(withOwnSettings(d, 1, false), 1)).toBe(false);
	});

	it("changes to a face with its own tweaks do not touch the card's style", () => {
		const d = withOwnSettings(base, 1, true);
		const r = apply(d, 1, (x) => ({
			...x,
			style: "classic",
			packVariant: "v2",
			options: { ...x.options, showFlavor: false },
		}));
		expect(r.style).toBe("borderless");
		expect(r.options.showFlavor).toBe(true);
		expect(r.faces[1]?.settings?.style).toBe("classic");
		expect(r.faces[1]?.settings?.packVariant).toBe("v2");
		expect(r.faces[1]?.settings?.options.showFlavor).toBe(false);
		expect(project(r, 1).style).toBe("classic");
		expect(project(r, 0).style).toBe("borderless");
	});

	it("whatever does not belong to the face (collection, status) goes to the card", () => {
		const d = withOwnSettings(base, 1, true);
		const r = apply(d, 1, (x) => ({ ...x, collection: "c2", status: "ready" }));
		expect(r.collection).toBe("c2");
		expect(r.status).toBe("ready");
		expect(r.faces[1]?.settings?.style).toBe("borderless");
	});
});
