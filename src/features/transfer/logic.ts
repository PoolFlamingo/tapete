import type { AppError } from "@/bindings/AppError";
import type { Newer } from "@/bindings/Newer";
import type { PackageInfo } from "@/bindings/PackageInfo";
import type { PackageMode } from "@/bindings/PackageMode";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { ReviewedDeck } from "@/bindings/ReviewedDeck";
import type { SenderState } from "@/bindings/SenderState";
import type { TransferChoice } from "@/bindings/TransferChoice";
import type { TransferDecision } from "@/bindings/TransferDecision";
import type { TransferProgress } from "@/bindings/TransferProgress";
import type { TransferResolution } from "@/bindings/TransferResolution";
import { markForTranslation } from "@/components/language-provider";

/**
 * The pure logic of the deck transfer screens (without React or Rust): what the person chooses for
 * each deck in the offer and what is needed to be able to go on. The screen only paints this; it is
 * decided here.
 */

/** What the person has chosen for a deck of the offer. */
export type Choice = {
	choice: TransferChoice;
	/** Only counts if the deck already exists here and “No” has not been said. */
	resolution: TransferResolution | null;
};

/** When the offer arrives: everything “with proxies” (or the deck as is) and nothing resolved. */
export function initialChoices(offer: ReviewedDeck[]): Choice[] {
	return offer.map(() => ({ choice: "withProxies", resolution: null }));
}

/** The accepted decks that already exist here and do not yet say what to do. */
export function unresolvedConflicts(offer: ReviewedDeck[], chosen: Choice[]): number[] {
	return offer
		.map((d, i) => (d.conflict && chosen[i]?.choice !== "no" && !chosen[i]?.resolution ? i : -1))
		.filter((i) => i >= 0);
}

/** Is at least one deck accepted? */
export function anythingLeft(chosen: Choice[]): boolean {
	return chosen.some((e) => e.choice !== "no");
}

/** The answer can be sent: something accepted and nothing left to resolve. */
export function canRespond(offer: ReviewedDeck[], chosen: Choice[]): boolean {
	return chosen.length === offer.length && unresolvedConflicts(offer, chosen).length === 0;
}

/** What is sent to Rust. */
export function toDecisions(offer: ReviewedDeck[], chosen: Choice[]): TransferDecision[] {
	return offer.map((d, i) => {
		const e = chosen[i] ?? { choice: "no" as const, resolution: null };
		return {
			index: i,
			choice: e.choice,
			resolution: d.conflict && e.choice !== "no" ? e.resolution : null,
		};
	});
}

/** The decks here that are going to be replaced (their ids). */
export function replacedDecks(offer: ReviewedDeck[], chosen: Choice[]): string[] {
	return offer.flatMap((d, i) => {
		const e = chosen[i];
		return d.conflict && e && e.choice !== "no" && e.resolution === "replace"
			? [d.conflict.deckId]
			: [];
	});
}

/** “Original cards only” only makes sense if the deck has proxies. */
export function optionsFor(d: ReviewedDeck): TransferChoice[] {
	return d.deck.proxies ? ["withProxies", "originalsOnly", "no"] : ["withProxies", "no"];
}

/** Which of the two copies is more recent, for the “you already have it” notice. */
export function whichIsNewer(m: Newer): Newer {
	return m;
}

/** What something weighs, in a short phrase (`1,2 MB`, `340 KB`). */
export function formatBytes(bytes: number, locale = "es"): string {
	const n = (v: number, dec: number) =>
		new Intl.NumberFormat(locale, { maximumFractionDigits: dec }).format(v);
	if (bytes < 1024) return `${n(bytes, 0)} B`;
	if (bytes < 1024 * 1024) return `${n(bytes / 1024, 0)} KB`;
	if (bytes < 1024 * 1024 * 1024)
		return `${n(bytes / 1024 / 1024, bytes < 10 * 1024 * 1024 ? 1 : 0)} MB`;
	return `${n(bytes / 1024 / 1024 / 1024, 1)} GB`;
}

/** What a package weighs in this mode. */
export function packageSize(i: PackageInfo | undefined, mode: PackageMode): number {
	if (!i) return 0;
	return mode === "optimized" ? i.optimizedSize : mode === "original" ? i.size : i.originalsSize;
}

/** The 8-digit code in two groups of four (`1234 5678`). */
export function formatDigits(c: string): string {
	return c.length === 8 ? `${c.slice(0, 4)} ${c.slice(4)}` : c;
}

/** What is left before the code expires, like `4:32` (never negative). */
export function countdown(expiresMs: number, nowMs: number): string {
	const s = Math.max(0, Math.ceil((expiresMs - nowMs) / 1000));
	return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** How far along (0–100) the deck being moved is, adding those already finished. */
export function percent(p: TransferProgress | null): number {
	if (!p || p.decksTotal === 0) return 0;
	const deck = p.total > 0 ? p.doneCount / p.total : 0;
	return Math.min(100, Math.round(((p.decksDone + deck) / p.decksTotal) * 100));
}

/** There is an exchange in progress that closing the screen would cancel. */
export function isReceiverBusy(e: ReceiverState | null): boolean {
	return (
		!!e &&
		(["pendingRequest", "connected", "offer", "receiving"] as ReceiverState["phase"][]).includes(
			e.phase,
		)
	);
}

export function isReceiverDone(e: ReceiverState | null): boolean {
	return (
		!!e &&
		(["finished", "cancelled", "expired", "error"] as ReceiverState["phase"][]).includes(e.phase)
	);
}

export function isSenderBusy(e: SenderState | null): boolean {
	return !!e && !(["finished", "cancelled", "error"] as SenderState["phase"][]).includes(e.phase);
}

/** The texts for what can go wrong. The Rust data only carries the `reason`. */
const REASONS: Record<string, string> = {
	game_code: markForTranslation(
		"That is the code of a game (it starts with TP1-). Here you need the one from “Receive a deck” (it starts with TPD1-).",
	),
	deck_code: markForTranslation(
		"That is the code from “Receive a deck” (it starts with TPD1-), not a game code.",
	),
	code: markForTranslation("That code isn't valid: copy all of it; it starts with TPD1-."),
	expired: markForTranslation("The code has expired: ask for a new one on the receiving device."),
	declined: markForTranslation("The other device didn't accept the transfer."),
	busy: markForTranslation("The other device is already receiving from someone: wait a moment."),
	version: markForTranslation(
		"The two devices have different versions of the app: update them both.",
	),
	not_admitted: markForTranslation(
		'That device didn\'t let the connection in. Close and reopen "Receive" on it, or use its code.',
	),
	not_waiting: markForTranslation(
		"The other device isn't waiting for a deck. Open “Receive” on it and use the new code.",
	),
	gone: markForTranslation("That device is no longer nearby: check the list again."),
	yourself: markForTranslation("That code belongs to this same device."),
	connection: markForTranslation(
		'Couldn\'t reach the other device. Check that you both have internet and that it still has the app open on "Receive".',
	),
	cut: markForTranslation(
		"The connection dropped. Anything that had fully arrived has been saved: try again with better coverage.",
	),
	no_space: markForTranslation(
		"There isn't enough free space on this device. Free up some space or choose only the original cards.",
	),
	no_space_there: markForTranslation(
		"The other device doesn't have enough free space. It can free up some space or receive only the original cards.",
	),
	timeout: markForTranslation("The other device took too long to respond."),
	protocol: markForTranslation("The other device sent something this app doesn't understand."),
	mdns: markForTranslation("This device can't look for others on the local network."),
	fingerprint: markForTranslation("The deck arrived damaged and wasn't saved. Try again."),
	package: markForTranslation("The other device sent something this app doesn't understand."),
	offer: markForTranslation("The other device sent something this app doesn't understand."),
	offer_too_big: markForTranslation("That's too many decks to send at once: send fewer."),
	missing_resolution: markForTranslation("Choose what to do with the decks you already have."),
	no_offer: markForTranslation("There's nothing left to choose."),
	sending: markForTranslation("A transfer is already in progress."),
	decks: markForTranslation("Choose between 1 and 32 decks."),
};

/**
 * A deck transfer error in one sentence: the text of its `reason` if it is here and, otherwise, the
 * general one for its code (`mensaje`, that of `useLang`).
 */
export function errorText(
	e: AppError | unknown,
	t: (es: string, vars?: Record<string, string | number>) => string,
	message: (e: unknown) => string,
): string {
	const reason = (e as AppError | undefined)?.params?.reason;
	const text = reason ? REASONS[reason] : undefined;
	return text ? t(text) : message(e);
}

/** Is this a “Receive” code (`TPD1-…`) or pasted text that looks like one? */
export function looksLikeDeckCode(text: string): boolean {
	// `PBD1-`: the prefix up to 4.2.
	return /^(TPD1|PBD1)-/.test(text.replace(/\s+/g, ""));
}
