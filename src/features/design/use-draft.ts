import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";
import type { DesignWarning } from "@/bindings/DesignWarning";
import { useLang } from "@/components/language-provider";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { applyToDeck, type CardGroup, removeDesign, usedNumbers } from "./groups";

const COLLECTION_KEY = "tapete.disenar.coleccion";

/** How long without changes before painting the preview again (Pablo, 2026-10-20): repainting on
 *  every letter while typing is annoying. */
const VIEW_WAIT_MS = 1000;

/** The last collection used for new drafts (on this device). */
export function rememberedCollection(): string | null {
	try {
		return localStorage.getItem(COLLECTION_KEY);
	} catch {
		return null;
	}
}

export function rememberCollection(id: string | null) {
	try {
		if (id) localStorage.setItem(COLLECTION_KEY, id);
		else localStorage.removeItem(COLLECTION_KEY);
	} catch {
		/* no storage */
	}
}

/**
 * The design being edited: the card's one if it already has it; otherwise, a draft requested from
 * Rust (Scryfall data in English and Spanish). It lives here until “Save”: then Rust paints the
 * thumbnail and the card goes into the deck with a single `setCartas` (undo keeps working).
 *
 * The preview is registered in Rust once the design has been left untouched for a second
 * (`VIEW_WAIT_MS`; on changing card, face or language, at once), and the warnings (text that does
 * not fit, missing symbols…) after 400 ms.
 */
export function useDraft(
	group: CardGroup | null,
	face: number,
	lang: DesignLang,
	/** The copy of the group being edited (its position). */
	copy: number,
	/** Changes when collections, fonts or packs change: it is painted again. */
	resources: unknown,
) {
	const { message } = useLang();
	const [design, setDesign] = useState<CardDesign | null>(null);
	const [original, setOriginal] = useState<CardDesign | null>(null);
	const [loading, setLoading] = useState(false);
	// The registered fingerprint and the design it belongs to (to know whether it is up to date).
	const [fingerprint, setFingerprint] = useState<{ h: string; of: CardDesign } | null>(null);
	const [notices, setNotices] = useState<DesignWarning[]>([]);
	const [saving, setSaving] = useState(false);
	// Goes up when the design is removed: the card asks for a new draft again.
	const [reloadCount, setReloadCount] = useState(0);
	const main = group?.cards[copy] ?? group?.cards[0] ?? null;
	const mainId = main?.id ?? null;
	const key = group?.key ?? null;
	// Written by hand and not designed yet: writing it again asks for another draft.
	const ownData = main && !main.design ? main.ownData : undefined;
	const ownVersion = useMemo(() => JSON.stringify(ownData), [ownData]);
	// So as not to overwrite a draft with the answer for a previous card.
	const generation = useRef(0);

	// When the card changes: its design, or a new draft.
	useEffect(() => {
		const ticket = ++generation.current;
		setFingerprint(null);
		setNotices([]);
		if (!group || !main || !group.linked) {
			setDesign(null);
			setOriginal(null);
			return;
		}
		if (main.design) {
			setDesign(main.design);
			setOriginal(main.design);
			return;
		}
		setDesign(null);
		setOriginal(null);
		setLoading(true);
		const cards = useDeck.getState().deck?.cards ?? [];
		call("design_draft", {
			card: main,
			used: usedNumbers(cards),
			collection: rememberedCollection(),
			lang,
		})
			.then((b) => {
				if (generation.current !== ticket) return;
				setDesign(b.design);
				// A freshly made draft is not a change: “Discard” goes back to it.
				setOriginal(b.design);
				for (const a of b.warnings) setNotices((v) => [...v, a]);
			})
			.catch((e) => toast.error(message(e)))
			.finally(() => generation.current === ticket && setLoading(false));
	}, [key, mainId, reloadCount, ownVersion]);

	// If the card's design changes from outside (batch drafts, undo, renumber) and there is nothing
	// unsaved here, the new one is taken.
	const fromOutside = main?.design;
	const untouched = JSON.stringify(design) === JSON.stringify(original);
	useEffect(() => {
		if (!fromOutside || !untouched) return;
		if (JSON.stringify(fromOutside) === JSON.stringify(original)) return;
		setDesign(fromOutside);
		setOriginal(fromOutside);
	}, [fromOutside]);

	// Preview: registered once `VIEW_WAIT_MS` passes without changes (at once if it is another card,
	// face, language or resources); if several arrive while one is running, only the last one.
	const queue = useRef<{ inFlight: boolean; pending: (() => void) | null }>({
		inFlight: false,
		pending: null,
	});
	const lastInputs = useRef<unknown[] | null>(null);
	useEffect(() => {
		if (!design) return;
		const ticket = generation.current;
		const r = queue.current;
		const inputs = [generation.current, face, lang, resources];
		const before = lastInputs.current;
		lastInputs.current = inputs;
		const same = !!before && before.every((v, i) => Object.is(v, inputs[i]));
		const request = () => {
			r.inFlight = true;
			call("design_register", { design, face: face, lang })
				.then((h) => generation.current === ticket && setFingerprint({ h, of: design }))
				.catch((e) => toast.error(message(e)))
				.finally(() => {
					r.inFlight = false;
					const p = r.pending;
					r.pending = null;
					p?.();
				});
		};
		const launch = () => {
			if (r.inFlight) r.pending = request;
			else request();
		};
		if (!same) {
			launch();
			return;
		}
		const id = setTimeout(launch, VIEW_WAIT_MS);
		return () => clearTimeout(id);
	}, [design, face, lang, message, resources]);

	// Warnings.
	useEffect(() => {
		if (!design) return;
		const id = setTimeout(() => {
			call("design_fit_report", { design, lang })
				.then(setNotices)
				.catch(() => {});
		}, 400);
		return () => clearTimeout(id);
	}, [design, lang, resources]);

	const change = useCallback((f: (d: CardDesign) => CardDesign) => {
		setDesign((d) => (d ? f(d) : d));
	}, []);

	const save = useCallback(
		async (all: boolean, ready?: boolean) => {
			if (!design || !group || !main) return false;
			const deck = useDeck.getState().deck;
			if (!deck) return false;
			setSaving(true);
			try {
				const d: CardDesign =
					ready === undefined ? design : { ...design, status: ready ? "ready" : "draft" };
				const created = await call("design_save", {
					card: main,
					design: d,
					lang: deck.settings.designLang,
				});
				useDeck.getState().setCards((cs) => applyToDeck(cs, group, main.id, created, all));
				if (d.collection !== undefined) rememberCollection(d.collection ?? null);
				setDesign(created.design ?? d);
				setOriginal(created.design ?? d);
				return true;
			} catch (e) {
				toast.error(message(e));
				return false;
			} finally {
				setSaving(false);
			}
		},
		[design, group, main, message],
	);

	const remove = useCallback(
		(all: boolean) => {
			if (!group || !main) return;
			const ids = new Set(all ? group.cards.map((c) => c.id) : [main.id]);
			useDeck.getState().setCards((cs) => removeDesign(cs, ids));
			setReloadCount((n) => n + 1);
		},
		[group, main],
	);

	const changed = JSON.stringify(design) !== JSON.stringify(original);

	return {
		design,
		change: change,
		loading: loading,
		fingerprint: fingerprint?.h ?? null,
		/** The fingerprint is that of the current design (not of an earlier one). */
		upToDate: !!design && fingerprint?.of === design,
		notices: notices,
		save: save,
		saving: saving,
		remove: remove,
		changed: changed,
		discard: () => setDesign(original),
	};
}
