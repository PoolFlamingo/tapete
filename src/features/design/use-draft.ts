import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";
import type { DesignWarning } from "@/bindings/DesignWarning";
import { useLang } from "@/components/language-provider";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { applyToDeck, type CardGroup, removeDesign, usedNumbers } from "./groups";

const COLLECTION_KEY = "proxybuilder.disenar.coleccion";

/** Cuánto sin cambios antes de volver a pintar la vista previa (Pablo, 20/10/2026):
 *  repintar a cada letra al escribir molesta. */
const VIEW_WAIT_MS = 1000;

/** La última colección usada para los borradores nuevos (en este equipo). */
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
		/* sin almacenamiento */
	}
}

/**
 * El diseño que se está editando: el de la carta si ya lo tiene; si no, un
 * borrador que pide a Rust (datos de Scryfall en inglés y español). Vive aquí
 * hasta «Guardar»: entonces Rust pinta la miniatura y la carta va al deck con
 * un solo `setCartas` (deshacer sigue funcionando).
 *
 * La vista previa se registra en Rust cuando se deja de tocar el diseño un
 * segundo (`ESPERA_VISTA_MS`; al cambiar de carta, cara o idioma, al
 * momento) y los avisos (texto que no cabe, símbolos que faltan…) con 400 ms.
 */
export function useDraft(
	group: CardGroup | null,
	face: number,
	lang: DesignLang,
	/** La copia del grupo que se edita (su posición). */
	copy: number,
	/** Cambia cuando cambian colecciones, letras o packs: se vuelve a pintar. */
	resources: unknown,
) {
	const { mensaje: message } = useLang();
	const [design, setDesign] = useState<CardDesign | null>(null);
	const [original, setOriginal] = useState<CardDesign | null>(null);
	const [loading, setLoading] = useState(false);
	// La huella registrada y el diseño del que es (para saber si está al día).
	const [fingerprint, setFingerprint] = useState<{ h: string; de: CardDesign } | null>(null);
	const [notices, setNotices] = useState<DesignWarning[]>([]);
	const [saving, setSaving] = useState(false);
	// Sube al quitar el diseño: la carta vuelve a pedir un borrador nuevo.
	const [reloadCount, setReloadCount] = useState(0);
	const main = group?.cartas[copy] ?? group?.cartas[0] ?? null;
	const mainId = main?.id ?? null;
	const key = group?.clave ?? null;
	// Para no pisar un borrador con la respuesta de una carta anterior.
	const generation = useRef(0);

	// Al cambiar de carta: su diseño, o un borrador nuevo.
	useEffect(() => {
		const ticket = ++generation.current;
		setFingerprint(null);
		setNotices([]);
		if (!group || !main || !group.vinculada) {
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
				// Un borrador recién hecho no es un cambio: «Descartar» vuelve a él.
				setOriginal(b.design);
				for (const a of b.avisos) setNotices((v) => [...v, a]);
			})
			.catch((e) => toast.error(message(e)))
			.finally(() => generation.current === ticket && setLoading(false));
	}, [key, mainId, reloadCount]);

	// Si el diseño de la carta cambia por fuera (borradores en bloque,
	// deshacer, renumerar) y aquí no hay nada sin guardar, se toma el nuevo.
	const fromOutside = main?.design;
	const untouched = JSON.stringify(design) === JSON.stringify(original);
	useEffect(() => {
		if (!fromOutside || !untouched) return;
		if (JSON.stringify(fromOutside) === JSON.stringify(original)) return;
		setDesign(fromOutside);
		setOriginal(fromOutside);
	}, [fromOutside]);

	// Vista previa: se registra al pasar `ESPERA_VISTA_MS` sin cambios (al
	// momento si es otra carta, cara, idioma o recursos); si llegan varios
	// mientras hay uno en marcha, solo el último.
	const queue = useRef<{ enVuelo: boolean; pendiente: (() => void) | null }>({
		enVuelo: false,
		pendiente: null,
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
			r.enVuelo = true;
			call("design_register", { design, face: face, lang })
				.then((h) => generation.current === ticket && setFingerprint({ h, de: design }))
				.catch((e) => toast.error(message(e)))
				.finally(() => {
					r.enVuelo = false;
					const p = r.pendiente;
					r.pendiente = null;
					p?.();
				});
		};
		const launch = () => {
			if (r.enVuelo) r.pendiente = request;
			else request();
		};
		if (!same) {
			launch();
			return;
		}
		const id = setTimeout(launch, VIEW_WAIT_MS);
		return () => clearTimeout(id);
	}, [design, face, lang, message, resources]);

	// Avisos.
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
				useDeck.getState().setCartas((cs) => applyToDeck(cs, group, main.id, created, all));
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
			const ids = new Set(all ? group.cartas.map((c) => c.id) : [main.id]);
			useDeck.getState().setCartas((cs) => removeDesign(cs, ids));
			setReloadCount((n) => n + 1);
		},
		[group, main],
	);

	const changed = JSON.stringify(design) !== JSON.stringify(original);

	return {
		design,
		cambiar: change,
		cargando: loading,
		huella: fingerprint?.h ?? null,
		/** La huella es la del diseño de ahora (no de uno anterior). */
		alDia: !!design && fingerprint?.de === design,
		avisos: notices,
		guardar: save,
		guardando: saving,
		quitar: remove,
		cambiado: changed,
		descartar: () => setDesign(original),
	};
}
