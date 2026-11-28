import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import type { TableOriginal } from "@/bindings/TableOriginal";
import type { Zone } from "@/bindings/Zone";
import { readLanguage } from "@/components/language-provider";
import { call } from "@/lib/ipc";
import { languageInfo as datosDeIdioma } from "@/lib/languages";
import { useOriginals, wantsOriginal } from "@/stores/originals-store";
import { useTable } from "@/stores/table-store";
import { requestView } from "./connection";

/**
 * **"Originals in my language"** (E9) from the screen. For each player you can
 * ask to see their Scryfall cards with the printing in the interface language
 * (or the English one) instead of their proxies. Rust looks up each printing and
 * downloads its images (`table_originals`, lazy and at its own pace) and reports
 * each one through `mesa://originales`; here the faces of that player's cards
 * are swapped in the store. It is only for this screen.
 */

/** The card language Rust will use: languages without printed cards ask for English. */
export function cardLanguage(): string {
	const l = readLanguage();
	return datosDeIdioma(l).printed ? l : "en";
}

let listening = false;
/** What has already been requested from Rust in this language (not to repeat it on each patch). */
const requested = new Set<string>();

function startListening() {
	if (listening) return;
	listening = true;
	void listen<TableOriginal>("mesa://originales", (e) => {
		if (e.payload.language !== cardLanguage()) return;
		useOriginals.getState().receive(e.payload);
		useTable.getState().reapplyOriginals();
	});
}

/** Asks Rust for the missing ones of the players in this mode: first battlefield, then hand and the rest. */
export function requestOriginals() {
	const o = useOriginals.getState();
	const language = cardLanguage();
	if (o.language !== language) {
		o.forgetFaces(language);
		requested.clear();
	}
	const order = (z: Zone | "") => (z === "battlefield" ? 0 : z === "hand" ? 1 : 2);
	const cards = Object.values(useTable.getState().cards)
		.filter((c) => wantsOriginal(c, o))
		.sort(
			(a, b) =>
				order(a.zone.type === "owned" ? a.zone.zone : "") -
				order(b.zone.type === "owned" ? b.zone.zone : ""),
		);
	const ids: string[] = [];
	for (const c of cards) {
		const id = c.origin?.scryfallId;
		if (id && !requested.has(id) && !ids.includes(id)) ids.push(id);
	}
	if (ids.length === 0) return;
	for (const id of ids) requested.add(id);
	void call("table_originals", { ids, language: language }).catch(() => {
		for (const id of ids) requested.delete(id);
	});
}

/** Changes a player's mode: their cards switch to the originals or go back to how they have them. */
export function toggleOriginals(player: PlayerId) {
	startListening();
	const o = useOriginals.getState();
	const turnOn = !o.modes[player];
	o.activate(player, turnOn);
	if (turnOn) {
		requestOriginals();
		useTable.getState().reapplyOriginals();
	} else {
		// Rust has the previous faces: the whole view is requested.
		void requestView();
	}
}

/** While the table is open, whatever newly arrives from those players is requested too. */
export function useUpToDateOriginals() {
	const version = useTable((s) => s.version);
	const has = useOriginals(
		(s) => Object.keys(s.modes).length > 0 || Object.keys(s.withoutImage).length > 0,
	);
	useEffect(() => {
		if (!has) return;
		const i = window.setTimeout(requestOriginals, 400);
		return () => window.clearTimeout(i);
	}, [has, version]);
}

/**
 * In a replay, the cards whose own image did not reach this app before the game
 * was saved (those of an opponent that never came out) are seen with their
 * Scryfall original instead of a card back. Those without a link stay as they
 * are.
 */
export async function originalsWithoutImage() {
	try {
		const ids = await call("replay_missing_images");
		if (ids.length === 0) return;
		startListening();
		useOriginals.getState().setWithoutImage(ids);
		requestOriginals();
		useTable.getState().reapplyOriginals();
	} catch {
		// Without this they look as before: the back with the name.
	}
}
