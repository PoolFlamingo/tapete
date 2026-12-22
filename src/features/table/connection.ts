import { Channel } from "@tauri-apps/api/core";
import { toast } from "sonner";
import type { TableConfig } from "@/bindings/TableConfig";
import type { TableMessage } from "@/bindings/TableMessage";
import type { TableView } from "@/bindings/TableView";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useChat } from "@/stores/chat-store";
import { useJob } from "@/stores/job-store";
import { useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useDice } from "./dice/queue";
import { reactInReplay, reactToEvent } from "./event-reactions";
import { preload } from "./preload";
import type { Sector } from "./roulette/math";
import {
	close as closeRoulette,
	needsRoulette,
	startSpin,
	stop,
	useRoulette,
} from "./roulette/state";
import { useScreen } from "./screen";

/**
 * **The screen and Rust's game.** It subscribes through a channel
 * (`tauri::ipc::Channel`, in order): the whole view arrives and then one patch
 * per event. If a patch does not follow the previous one, the view is requested.
 */
let channel: Channel<TableMessage> | null = null;

export async function requestView() {
	try {
		useTable.getState().receiveView(await call("table_view"));
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
	}
}

/**
 * While the images of the first view are preloading, what arrives waits here and
 * is then applied in order (a patch never gets ahead of its view).
 */
let queued: TableMessage[] | null = null;

/**
 * The guest learns that the game is starting from a notice, without having
 * launched anything: their roulette comes out when the view arrives. It is noted
 * here so as not to confuse that first view with that of resuming a saved game.
 */
let startsOnline = false;

export function awaitStartingPick() {
	startsOnline = true;
}

const sectorsFrom = (v: TableView): Sector[] =>
	v.players.map((j) => ({ id: j.id, name: j.name, color: j.color }));

const isMine = (v: TableView) => {
	const netRole = useNet.getState().role;
	return netRole !== null && netRole !== "spectator" && v.me === v.general.turn.first;
};

/** Did the engine draw it? If it was chosen by hand or the loser starts, there is nothing to draw. */
async function wasStartingPicked(): Promise<boolean> {
	try {
		return !(await call("table_match")).starter;
	} catch {
		return true; // whoever is only watching has no match
	}
}

/** Shows the first view's roulette, if due. Resolves once it has been seen. */
async function startingPickFromFirstView(v: TableView): Promise<void> {
	const spinning = useRoulette.getState().rotation !== null;
	const online = startsOnline;
	startsOnline = false;
	if (!needsRoulette(v) || (!spinning && !(online && (await wasStartingPicked())))) {
		closeRoulette();
		return;
	}
	await stop(v.general.turn.first, sectorsFrom(v), isMine(v));
}

/** "Another game" or the next one of a match: it loads nothing, but it is also drawn. */
async function startingPickFromNewGame(v: TableView) {
	if (!needsRoulette(v) || !(await wasStartingPicked())) return;
	await stop(v.general.turn.first, sectorsFrom(v), isMine(v));
	closeRoulette();
}

function onMessage(m: TableMessage) {
	if (queued) {
		queued.push(m);
		return;
	}
	// The first view (opening the table): before showing it, its images and who starts.
	if (m.type === "view" && !useTable.getState().isActive) {
		queued = [];
		void Promise.all([preload(m.view), startingPickFromFirstView(m.view)]).finally(() => {
			const loadingSamples = queued ?? [];
			queued = null;
			apply(m);
			closeRoulette();
			for (const x of loadingSamples) onMessage(x);
		});
		return;
	}
	apply(m);
}

function apply(m: TableMessage) {
	const s = useTable.getState();
	switch (m.type) {
		case "view": {
			s.receiveView(m.view, m.log);
			// `s` is still the table as it was.
			reactInReplay(s);
			if (m.isNew && !useReplay.getState().isActive) void startingPickFromNewGame(m.view);
			break;
		}
		case "patch":
			if (!s.receivePatch(m.patch, m.event)) void requestView();
			// The rolls, to the dice layer.
			useDice.getState().enqueue(m.event);
			reactToEvent(m.event);
			break;
		case "closed":
			channel = null;
			queued = null;
			s.close();
			useReplay.getState().set(null);
			useChat.getState().clear();
			break;
		// Over the network: the host did not do something requested from here.
		case "rejection":
			useLive.getState().forgetDropped();
			useScreen.getState().setDragging(null);
			if (m.reason === "NotPermitted") break; // touching someone else's things does nothing, without a notice
			toast.error(
				errorMessage({ code: "Rejected", params: { reason: m.reason } }, standaloneTranslation),
			);
			break;
		// Someone will play the next game with another deck or list: everyone is told.
		case "deckChanged": {
			const who = s.players[m.player]?.name ?? "?";
			toast.info(standaloneTranslation(DECK_CHANGED, { who, deck: m.deck }));
			break;
		}
	}
}

/** Subscribes to the open game (if there is one). */
export async function subscribe(): Promise<boolean> {
	const c = new Channel<TableMessage>();
	c.onmessage = onMessage;
	channel = c;
	try {
		await call("table_subscribe", { channel: c });
		return true;
	} catch {
		channel = null;
		return false;
	}
}

/** Is there an open channel? (so as not to subscribe twice). */
export function isSubscribed(): boolean {
	return channel !== null;
}

/** The notice when someone changes deck between games. */
const DECK_CHANGED = markForTranslation("{who} will play the next game with “{deck}”");

/** The job bar's text while preparing the decks. */
const PREPARING = markForTranslation("Setting up the table…");

/**
 * Launches a table job (preparing the decks) with the progress in the job bar
 * and, on successful completion, `after` (by default, subscribing to the open
 * game).
 */
export async function withProgress(
	launch: () => Promise<number>,
	after: () => Promise<boolean> = subscribe,
): Promise<boolean> {
	const phase = standaloneTranslation(PREPARING);
	useJob.getState().start("table", phase);
	try {
		const job = await runJob("table://progress", "table://done", launch, (p) => {
			// All the progress on a scale from 0 to 1000 (several decks).
			const progress = p.total > 0 ? (p.deck + p.doneCount / p.total) / Math.max(1, p.decks) : 0;
			useJob.getState().advance(phase, Math.round(progress * 1000), 1000);
		});
		useJob.getState().setId(job.jobId);
		const end = await job.fin;
		if (end.error) {
			toast.error(errorMessage(end.error, standaloneTranslation));
			return false;
		}
		return await after();
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	} finally {
		useJob.getState().finish();
	}
}

/**
 * Prepares a new game: if who starts is going to be drawn, the roulette spins
 * meanwhile (the seat order is that of `config`). If something fails, it is removed.
 */
export async function withRoulette(
	config: TableConfig,
	prepare: () => Promise<boolean>,
): Promise<boolean> {
	if (config.first == null) {
		startSpin(config.players.map((j, id) => ({ id, name: j.name, color: j.color })));
	}
	const ok = await prepare();
	if (!ok) closeRoulette();
	return ok;
}

export function start(config: TableConfig): Promise<boolean> {
	return withRoulette(config, () => withProgress(() => call("table_start", { config })));
}

export function resumeGame(): Promise<boolean> {
	return withProgress(() => call("table_resume"));
}

/** Leaves the table: saving the game to continue it later, or ending it. */
export async function leave(save = false) {
	await call("table_leave", { save: save });
	channel = null;
	useTable.getState().close();
	useReplay.getState().set(null);
	useChat.getState().clear();
	// Over the network, leaving the table is leaving the game (Rust already left it).
	useNet.getState().forget();
}

/** Saves the game to its file (when changing screens or closing). */
export async function save() {
	if (!useTable.getState().isActive) return;
	try {
		await call("table_save");
	} catch {
		/* it is retried on close */
	}
}
