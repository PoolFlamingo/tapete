import { describe, expect, it } from "vitest";
import type { CardDesign } from "@/bindings/CardDesign";
import { hasSettings, project, updateOnFace, withOwnSettings } from "../per-face";

const base = {
	style: "borderless",
	status: "draft",
	collection: "c1",
	emblem: { kind: "inherit" },
	options: { originalName: "auto", showFlavor: true },
	faces: [{ texts: { es: {}, en: {}, otros: {} } }, { texts: { es: {}, en: {}, otros: {} } }],
} as unknown as CardDesign;

/** Aplica `f` como lo haría el store: sobre el diseño actual. */
const apply = (d: CardDesign, face: number, f: (d: CardDesign) => CardDesign) => {
	let r = d;
	updateOnFace((g) => {
		r = g(d);
	}, face)(f);
	return r;
};

describe("estilo y ajustes por cara", () => {
	it("una cara sin ajustes propios se edita como la carta", () => {
		const r = apply(base, 1, (d) => ({ ...d, style: "classic" }));
		expect(r.style).toBe("classic");
		expect(hasSettings(r, 1)).toBe(false);
	});

	it("dar ajustes propios parte de los de la carta y quitarlos los borra", () => {
		const d = withOwnSettings({ ...base, style: "extended" }, 1, true);
		expect(d.faces[1]?.ajustes?.style).toBe("extended");
		expect(d.faces[0]?.ajustes).toBeUndefined();
		expect(hasSettings(withOwnSettings(d, 1, false), 1)).toBe(false);
	});

	it("lo que cambia la cara con ajustes propios no toca el estilo de la carta", () => {
		const d = withOwnSettings(base, 1, true);
		const r = apply(d, 1, (x) => ({
			...x,
			style: "classic",
			variantePack: "v2",
			options: { ...x.options, showFlavor: false },
		}));
		expect(r.style).toBe("borderless");
		expect(r.options.showFlavor).toBe(true);
		expect(r.faces[1]?.ajustes?.style).toBe("classic");
		expect(r.faces[1]?.ajustes?.variantePack).toBe("v2");
		expect(r.faces[1]?.ajustes?.options.showFlavor).toBe(false);
		expect(project(r, 1).style).toBe("classic");
		expect(project(r, 0).style).toBe("borderless");
	});

	it("lo que no es de la cara (la colección, el estado) va a la carta", () => {
		const d = withOwnSettings(base, 1, true);
		const r = apply(d, 1, (x) => ({ ...x, collection: "c2", status: "ready" }));
		expect(r.collection).toBe("c2");
		expect(r.status).toBe("ready");
		expect(r.faces[1]?.ajustes?.style).toBe("borderless");
	});
});
