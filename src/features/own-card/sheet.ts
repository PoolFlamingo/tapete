import type { OwnFace } from "@/bindings/OwnFace";
import type { OwnLayout } from "@/bindings/OwnLayout";
import type { OwnSheet } from "@/bindings/OwnSheet";
import { markForTranslation } from "@/components/language-provider";

/** The sheet of a card written by hand, while it is being written (without React). */

export const EMPTY_FACE: OwnFace = {
	name: "",
	manaCost: "",
	typeLine: "",
	rules: "",
	power: "",
	toughness: "",
	loyalty: "",
	defense: "",
	colors: [],
};

export const EMPTY_SHEET: OwnSheet = { layout: "normal", rarity: "", faces: [EMPTY_FACE] };

export const OWN_LAYOUTS: { value: OwnLayout; label: string }[] = [
	{ value: "normal", label: markForTranslation("Normal") },
	{ value: "transform", label: markForTranslation("Transform (two faces)") },
	{ value: "modalDfc", label: markForTranslation("Modal double-faced") },
	{ value: "adventure", label: markForTranslation("Adventure") },
	{ value: "split", label: markForTranslation("Split##split card") },
];

/** With another layout: the second part appears empty, or waits unseen in case it comes back. */
export function withLayout(s: OwnSheet, layout: OwnLayout): OwnSheet {
	const second = layout !== "normal" && s.faces.length < 2;
	return { ...s, layout, faces: second ? [...s.faces, EMPTY_FACE] : s.faces };
}

/** What Rust gets: only the faces the layout has. */
export const toSend = (s: OwnSheet): OwnSheet => ({
	...s,
	faces: s.faces.slice(0, s.layout === "normal" ? 1 : 2),
});

export function withFace(s: OwnSheet, i: number, change: Partial<OwnFace>): OwnSheet {
	return { ...s, faces: s.faces.map((f, j) => (j === i ? { ...f, ...change } : f)) };
}

/** Puts what was read (pasted or from the image) over what was written: what the reading did not
 *  find stays as it was. */
export function fill(s: OwnSheet, read: OwnSheet): OwnSheet {
	const several = read.faces.length > 1;
	const faces = Array.from({ length: Math.max(s.faces.length, read.faces.length) }, (_, i) => {
		const before = s.faces[i] ?? EMPTY_FACE;
		const found = read.faces[i];
		if (!found) return before;
		const written = Object.entries(found).filter(([, v]) => v.length > 0);
		return { ...before, ...Object.fromEntries(written) } as OwnFace;
	});
	return {
		layout: several ? read.layout : s.layout,
		rarity: read.rarity || s.rarity,
		faces,
	};
}

/** Whether the reading found something to put in. */
export const foundSomething = (read: OwnSheet) =>
	read.faces.some((f) => Object.values(f).some((v) => v.length > 0));
