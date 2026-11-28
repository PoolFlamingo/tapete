import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import type { TableOriginal } from "@/bindings/TableOriginal";
import { readLanguage } from "@/components/language-provider";
import { call } from "@/lib/ipc";
import { languageInfo as datosDeIdioma } from "@/lib/languages";
import { useOriginals, wantsOriginal } from "@/stores/originals-store";
import { useTable } from "@/stores/table-store";
import { requestView } from "./connection";

/**
 * **«Originales en mi idioma»** (E9) desde la pantalla. Por cada jugador se
 * puede pedir ver sus cartas de Scryfall con la impresión en el idioma de la
 * interfaz (o la inglesa) en vez de sus proxies. Rust busca cada impresión y
 * baja sus imágenes (`table_originals`, perezoso y a su ritmo) y avisa de
 * cada una por `mesa://originales`; aquí se cambian las caras de las cartas
 * de ese jugador en el store. Es solo de esta pantalla.
 */

/** El idioma de cartas que Rust usará: los idiomas sin cartas impresas piden inglés. */
export function cardLanguage(): string {
	const l = readLanguage();
	return datosDeIdioma(l).impresas ? l : "en";
}

let listening = false;
/** Lo que ya se pidió a Rust en este idioma (para no repetirlo en cada parche). */
const requested = new Set<string>();

function startListening() {
	if (listening) return;
	listening = true;
	void listen<TableOriginal>("mesa://originales", (e) => {
		if (e.payload.idioma !== cardLanguage()) return;
		useOriginals.getState().recibir(e.payload);
		useTable.getState().reaplicarOriginales();
	});
}

/** Pide a Rust las que faltan de los jugadores en este modo: primero el campo, luego la mano y el resto. */
export function requestOriginals() {
	const o = useOriginals.getState();
	const language = cardLanguage();
	if (o.idioma !== language) {
		o.olvidarCaras(language);
		requested.clear();
	}
	const order = (z: string) => (z === "campo" ? 0 : z === "mano" ? 1 : 2);
	const cards = Object.values(useTable.getState().cartas)
		.filter((c) => wantsOriginal(c, o))
		.sort(
			(a, b) =>
				order(a.zona.tipo === "de" ? a.zona.zona : "") -
				order(b.zona.tipo === "de" ? b.zona.zona : ""),
		);
	const ids: string[] = [];
	for (const c of cards) {
		const id = c.origen?.scryfallId;
		if (id && !requested.has(id) && !ids.includes(id)) ids.push(id);
	}
	if (ids.length === 0) return;
	for (const id of ids) requested.add(id);
	void call("table_originals", { ids, language: language }).catch(() => {
		for (const id of ids) requested.delete(id);
	});
}

/** Cambia el modo de un jugador: sus cartas pasan a los originales o vuelven a como las tiene. */
export function toggleOriginals(player: PlayerId) {
	startListening();
	const o = useOriginals.getState();
	const turnOn = !o.modos[player];
	o.activar(player, turnOn);
	if (turnOn) {
		requestOriginals();
		useTable.getState().reaplicarOriginales();
	} else {
		// Las caras de antes las tiene Rust: se pide la vista entera.
		void requestView();
	}
}

/** Mientras la mesa está abierta, lo que llega de nuevo de esos jugadores también se pide. */
export function useUpToDateOriginals() {
	const version = useTable((s) => s.version);
	const has = useOriginals(
		(s) => Object.keys(s.modos).length > 0 || Object.keys(s.sinImagen).length > 0,
	);
	useEffect(() => {
		if (!has) return;
		const i = window.setTimeout(requestOriginals, 400);
		return () => window.clearTimeout(i);
	}, [has, version]);
}

/**
 * En una repetición, las cartas cuya imagen propia no llegó a esta app antes de
 * guardarse la partida (las de un rival que nunca salieron) se ven con su
 * original de Scryfall en vez de con un reverso. Las que no tienen vínculo se
 * quedan como están.
 */
export async function originalsWithoutImage() {
	try {
		const ids = await call("replay_missing_images");
		if (ids.length === 0) return;
		startListening();
		useOriginals.getState().ponerSinImagen(ids);
		requestOriginals();
		useTable.getState().reaplicarOriginales();
	} catch {
		// Sin esto se ven como antes: el reverso con el nombre.
	}
}
