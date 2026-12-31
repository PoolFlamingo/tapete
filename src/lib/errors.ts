import type { AppError } from "@/bindings/AppError";
import type { ErrorCode } from "@/bindings/ErrorCode";
import { markForTranslation } from "@/components/language-provider";

/**
 * The text of each Rust error code (`src-tauri/src/error.rs`), in English (the source
 * language); `t()` turns it into the interface language. The `{data}` placeholders come from
 * `params`.
 */
const TEXTS: Record<ErrorCode, string> = {
	Network: markForTranslation("No connection, or the server isn't responding."),
	RateLimited: markForTranslation("The service is asking us to slow down. Try again in a moment."),
	NotFound: markForTranslation("What you were looking for wasn't found."),
	Io: markForTranslation("Couldn't read from or write to the disk."),
	Db: markForTranslation("The local library returned an error."),
	InvalidInput: markForTranslation("The data isn't valid."),
	Cancelled: markForTranslation("Cancelled."),
	Pdf: markForTranslation("Couldn't create the PDF."),
	Image: markForTranslation("Couldn't process the image."),
	Unsupported: markForTranslation("That file format isn't supported."),
	Busy: markForTranslation("A job is running; wait for it to finish."),
	Internal: markForTranslation("Unexpected internal error."),
	Rejected: markForTranslation("The table doesn't allow that right now."),
	Server: markForTranslation("The server returned an error."),
};

/** The game is paused: said by the engine and, before asking it, by the screen (`table/actions.ts`). */
export const PAUSED = markForTranslation("The game is paused: resume it to keep playing.");

/**
 * The table's rejections (`table_engine::Rejection`, in `params.reason`), the update that waits for
 * the game (`Busy` with `reason: game_open`) and the Tapete server's errors (`params.code`),
 * with their own text. Whatever is not here comes out with the general text of its code.
 */
const REASONS: Partial<Record<ErrorCode, Record<string, string>>> = {
	Busy: {
		game_open: markForTranslation("A game is open: finish it or leave the table to update."),
	},
	InvalidInput: {
		missing_list: markForTranslation(
			"This deck has more cards than are played: choose a game list.",
		),
		list: markForTranslation("The game list isn't valid for this format: review it."),
		experimental_list: markForTranslation(
			"That list has experimental cards and this game doesn't allow them: turn on “Allow experimental cards”.",
		),
		unnamed_list: markForTranslation("Give the list a name."),
		code: markForTranslation("That code isn't valid: copy all of it, it starts with TP1-."),
		// The one for a deck transfer code (`TPD1-…`) pasted where a game's goes.
		deck_code: markForTranslation(
			"That is the code from “Receive a deck” (it starts with TPD1-), not a game code.",
		),
		deck: markForTranslation("Choose a deck to play."),
		// Cards written by hand (`design/own_cards.rs`).
		empty_name: markForTranslation("Give the card a name."),
		linked: markForTranslation("That card is linked to a real one: its data comes from there."),
		identity: markForTranslation("That file is not a Tapete identity."),
		// Friends and messages (`commands/friends.rs`).
		friends_off: markForTranslation("First agree to use friends."),
		message_too_long: markForTranslation("The message is too long."),
		empty: markForTranslation("Write something before sending it."),
		no_relay: markForTranslation(
			"That game can't be shared remotely yet: wait a few seconds and try again.",
		),
	},
	// Those of `crate::error::{network_error, http_status_error}`: the why of a network failure.
	Network: {
		connection: markForTranslation(
			"Couldn't connect to the server. Check your connection and that your firewall or antivirus lets the app go online.",
		),
		timeout: markForTranslation("The server took too long to respond. Try again."),
		response: markForTranslation("The server sent a response the app doesn't understand."),
		refused: markForTranslation(
			"The server refused the request (error {status}). This is usually a VPN, a proxy or a blocked network: try another connection.",
		),
		status: markForTranslation("The server returned an error ({status}). Try again later."),
		no_reply: markForTranslation("The host isn't responding."),
		disconnected: markForTranslation("The connection to the game has been lost."),
	},
	NotFound: {
		no_room: markForTranslation("There's no online game open."),
		no_rejoin: markForTranslation("There is no longer any game to go back to."),
	},
	Rejected: {
		NotFound: markForTranslation("That card or player is no longer there."),
		NotPermitted: markForTranslation("That belongs to another player: you can't touch it."),
		EmptyZone: markForTranslation("There are no cards left there."),
		OutOfTurn: markForTranslation("Only the active player can do that."),
		Limit: markForTranslation("That's too much (a number or text exceeds the limit)."),
		NotAllowed: markForTranslation("That can't be done right now."),
		TurnControlled: markForTranslation(
			"Another player controls your turn: you can only chat or end their control.",
		),
		Paused: PAUSED,
		LoyaltyUsed: markForTranslation(
			"This planeswalker has already used a loyalty ability this turn.",
		),
		code: markForTranslation("The code isn't this game's: ask the host for a new one."),
		version: markForTranslation(
			"You have different versions of the app: both of you should update.",
		),
		full: markForTranslation("The game is full."),
		started: markForTranslation("The game has already started: you can join to watch."),
		no_deck: markForTranslation("The game started without you: you hadn't chosen a deck."),
		too_fast: markForTranslation("Too many actions in a row: wait a moment."),
		spectator: markForTranslation("You're watching: spectators can't play."),
		no_game: markForTranslation("The game hasn't started yet."),
		kicked: markForTranslation("The host has removed you from the game."),
		not_host: markForTranslation("Only the host can do that."),
		no_majority: markForTranslation(
			"Without most of the players connected nobody can play: wait for them to come back.",
		),
		not_active: markForTranslation("That host doesn't have most of the players yet."),
		game_is_open: markForTranslation("A game is open: leave the table to watch a replay."),
		no_log: markForTranslation("This game wasn't saved in full: it can't be replayed."),
		unfinished: markForTranslation("The game hasn't finished yet."),
		room_changed: markForTranslation(
			"The room changed while you were choosing: check the players and start again.",
		),
		not_yours: markForTranslation("Online, everyone changes only their own deck."),
		no_decks: markForTranslation(
			"After a host handover the next game of the match can't be opened: everyone's decks are no longer there.",
		),
		deck_change_off: markForTranslation("This game doesn't allow changing deck between games."),
		match_over: markForTranslation("The match is over: there is no next game."),
		replay: markForTranslation("You're watching a replay: you can't play."),
	},
	Unsupported: {
		version: markForTranslation(
			"This game is from a newer version of the app: update to watch it.",
		),
		// Android: its “install unknown apps” setting has been opened (`android::install_apk`).
		// “Identify by photo”: the live scanner (`recognize::live`).
		camera: markForTranslation("This device has no camera that can be used here."),
		camera_permission: markForTranslation(
			"Tapete needs permission to use the camera. Grant it in Android settings.",
		),
		install_permission: markForTranslation(
			"Android needs your permission to install the update: its setting has been opened. Allow installing apps from Tapete, come back and tap “Install” again.",
		),
	},
	// The Tapete server's codes (`params.code`; the server's `docs/api.md`).
	Server: {
		bad_request: markForTranslation("The server didn't understand the request."),
		payload_too_large: markForTranslation("The message is too long."),
		message_too_large: markForTranslation("The message is too long."),
		missing_signature: markForTranslation("The server didn't recognise this installation."),
		bad_key: markForTranslation("The server didn't recognise this installation."),
		bad_timestamp: markForTranslation("The server didn't recognise this installation."),
		bad_nonce: markForTranslation("The server didn't recognise this installation."),
		bad_signature: markForTranslation("The server didn't recognise this installation."),
		replayed_nonce: markForTranslation("The server didn't recognise this installation."),
		clock_skew: markForTranslation(
			"This device's clock is wrong: set it (or turn on automatic time) and try again.",
		),
		not_registered: markForTranslation("This device is no longer registered on the server."),
		player_blocked: markForTranslation("The server has blocked this installation."),
		app_outdated: markForTranslation(
			"This version of the app no longer works with friends: update it.",
		),
		rate_limited: markForTranslation("Too many in a row: wait a moment and try again."),
		too_many_connections: markForTranslation("Too many in a row: wait a moment and try again."),
		bad_encryption_key: markForTranslation(
			"That person's encryption key isn't properly signed: you can't message them.",
		),
		friend_code_not_found: markForTranslation("That friend code doesn't exist."),
		cannot_befriend_self: markForTranslation("That's your own code."),
		already_friends: markForTranslation("You're already friends."),
		blocked_by_you: markForTranslation("You've blocked that person: unblock them first."),
		daily_request_limit: markForTranslation(
			"You've sent too many friend requests today: try tomorrow.",
		),
		request_not_found: markForTranslation("That request no longer exists."),
		not_friends: markForTranslation("You're no longer friends: you can't message them."),
		recipient_inbox_full: markForTranslation(
			"That person has too many unread messages: wait until they read them.",
		),
		daily_report_limit: markForTranslation("You've sent too many reports today."),
		daily_contact_limit: markForTranslation(
			"You've sent several messages today: try again tomorrow.",
		),
		internal: markForTranslation("The server ran into a problem: try again later."),
		maintenance: markForTranslation("The server is under maintenance: try again in a few minutes."),
	},
};

/** Is it a Rust `AppError`? (What arrives from `invoke` is `unknown`.) */
export function isAppError(e: unknown): e is AppError {
	if (typeof e !== "object" || e === null) return false;
	const code = (e as { code?: unknown }).code;
	return typeof code === "string" && code in TEXTS;
}

/** Any error, in one sentence for the person. */
export function errorMessage(
	e: unknown,
	t: (es: string, vars?: Record<string, string | number>) => string,
): string {
	if (isAppError(e)) {
		const key = e.params.reason ?? e.params.code;
		const own = key ? REASONS[e.code]?.[key] : undefined;
		return t(own ?? TEXTS[e.code], e.params);
	}
	if (e instanceof Error) return e.message;
	return String(e);
}
