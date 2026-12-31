import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import { type Audio, envelope, hasFreeSlot, random, audio as tableAudio } from "./audio";
import { playSample, SAMPLES } from "./samples";

/**
 * **The table sounds** (H6): shuffle, draw, tap, play to the battlefield, move, turn over
 * (samples from `samples/`, with the synthesized sound as backup) and passing
 * the turn, "your turn", messages and the sparring ghost (synthesized with Web
 * Audio, without files). Which sound goes with each event is decided by
 * `eventSound` (pure, with a test); each kind has its switch in Settings >
 * Table. The dice sounds, in `dice/`.
 */
export type TableSound =
	| "shuffle"
	| "draw"
	| "tap"
	| "play"
	| "move"
	| "flip"
	| "commander"
	| "turn"
	| "yourTurn"
	| "chat"
	| "sparring";

/** Which Settings > Table switch each sound belongs to. */
export const SOUND_GROUP: Record<TableSound, "cards" | "turn" | "chat"> = {
	shuffle: "cards",
	draw: "cards",
	tap: "cards",
	play: "cards",
	move: "cards",
	flip: "cards",
	commander: "cards",
	turn: "turn",
	yourTurn: "turn",
	chat: "chat",
	sparring: "chat",
};

/**
 * The sound of a new event, if it has one. `me` is whoever plays here and
 * `active` the player whose turn it is already after the event: passing the turn
 * sounds different if it comes to me.
 */
export function eventSound(
	ev: Event,
	me: PlayerId | null,
	active: PlayerId | null,
): TableSound | null {
	const c = ev.change;
	if (c.type === "sparring") return "sparring";
	if (c.type === "restore") return c.undone === null ? "shuffle" : null;
	if (c.type !== "action") return null;
	// What was done by another player sounds like what was done.
	const a = c.action.type === "perPlayer" ? c.action.action : c.action;
	switch (a.type) {
		case "draw":
			return "draw";
		case "shuffle":
		case "mulligan":
		case "shuffleAllIn":
		case "allToBottomRandom":
			return "shuffle";
		case "tap":
		case "untapAll":
			return "tap";
		case "move":
			return a.to.zone.type === "owned" && a.to.zone.zone === "battlefield" ? "play" : "move";
		case "faceDown":
		case "switchFace":
		case "revealTop":
			return "flip";
		case "loyalty":
			return a.does.some((x) => x.type === "createToken") ? "play" : null;
		case "createToken":
		case "tokenCopy":
		case "playFaceDown":
			return "play";
		case "passTurn":
			// The ghosts attack: it is not my turn yet.
			if (c.ghosts?.type === "turn" && c.ghosts.attacks?.length) return "turn";
			return me !== null && active === me ? "yourTurn" : "turn";
		case "skipTurn":
			return me !== null && active === me ? "yourTurn" : "turn";
		case "chat":
		case "quickNotice":
			// What I write does not notify me.
			return ev.actor.type === "player" && ev.actor.id === me ? null : "chat";
		default:
			return null;
	}
}

const audio = (group: "cards" | "turn" | "chat"): Audio | null =>
	tableAudio((m) =>
		group === "cards" ? m.cardSounds : group === "turn" ? m.turnSounds : m.chatSounds,
	);

/** A note with a bell envelope: rises quickly and fades. */
function tone(
	a: Audio,
	t: number,
	hz: number,
	peak: number,
	duration: number,
	kind: OscillatorType,
) {
	const o = a.ctx.createOscillator();
	o.type = kind;
	o.frequency.value = hz;
	o.connect(envelope(a.ctx, t, peak, duration)).connect(a.output);
	o.start(t);
	o.stop(t + duration + 0.05);
}

/** A paper click: band-pass filtered noise. */
function paperSound(a: Audio, t: number, hz: number, q: number, peak: number, duration: number) {
	const f = a.ctx.createBufferSource();
	f.buffer = a.noise;
	f.playbackRate.value = random(0.8, 1.25);
	const b = a.ctx.createBiquadFilter();
	b.type = "bandpass";
	b.frequency.value = hz * random(0.9, 1.1);
	b.Q.value = q;
	f.connect(b)
		.connect(envelope(a.ctx, t, peak, duration))
		.connect(a.output);
	f.start(t);
	f.stop(t + duration + 0.03);
}

/** A short, low thud (a card on the table). */
function hit(a: Audio, t: number, hz: number, peak: number) {
	const o = a.ctx.createOscillator();
	o.type = "sine";
	o.frequency.setValueAtTime(hz, t);
	o.frequency.exponentialRampToValueAtTime(hz * 0.55, t + 0.06);
	o.connect(envelope(a.ctx, t, peak, 0.08)).connect(a.output);
	o.start(t);
	o.stop(t + 0.1);
}

/** Plays a table sound (if its switch is on and there is room). */
export function playSound(s: TableSound) {
	try {
		playWithoutNet(s);
	} catch {
		// Without an audio device it just does not sound: it never breaks the game.
	}
}

function playWithoutNet(s: TableSound) {
	const a = audio(SOUND_GROUP[s]);
	if (!a || !hasFreeSlot(a.ctx)) return;
	const t = a.ctx.currentTime;
	// The card ones, with real samples; if they are not ready yet, the synthesized one plays.
	if (s === "shuffle" && playSample(a, SAMPLES.shuffle, { t, volume: 0.8 })) return;
	if (s === "draw" && playSample(a, SAMPLES.draw, { t, volume: 0.7 })) return;
	if (s === "tap" && playSample(a, SAMPLES.tap, { t, volume: 0.6 })) return;
	if (s === "play" && playSample(a, SAMPLES.play, { t, volume: 0.9 })) return;
	if (s === "move" && playSample(a, SAMPLES.move, { t, volume: 0.45 })) return;
	// Quick and higher than a slide: a card that turns in the fingers.
	if (s === "flip" && playSample(a, SAMPLES.flip, { t, volume: 0.6, tone: random(1.3, 1.45) })) {
		return;
	}
	switch (s) {
		case "shuffle":
			// A fan of accelerating clicks, like cards coming together.
			for (let i = 0; i < 14; i++) {
				paperSound(a, t + (i / 14) ** 0.8 * 0.5, random(2600, 4200), 1.4, random(0.12, 0.22), 0.04);
			}
			break;
		case "draw":
			paperSound(a, t, 2200, 0.8, 0.28, 0.1);
			paperSound(a, t + 0.05, 4200, 1.5, 0.12, 0.05);
			break;
		case "tap":
			paperSound(a, t, 1500, 1.1, 0.2, 0.05);
			hit(a, t + 0.03, 240, 0.12);
			break;
		case "play":
			paperSound(a, t, 3000, 1.2, 0.3, 0.04);
			hit(a, t, 170, 0.4);
			break;
		case "move":
			paperSound(a, t, 2800, 1.2, 0.16, 0.035);
			break;
		case "flip":
			paperSound(a, t, 3400, 1.3, 0.2, 0.05);
			paperSound(a, t + 0.13, 2400, 1.1, 0.24, 0.05);
			break;
		case "commander":
			// Under the sound of playing a card: a low chord that opens and fades.
			hit(a, t + 0.16, 110, 0.4);
			tone(a, t + 0.16, 146.83, 0.16, 0.7, "sine");
			tone(a, t + 0.18, 220, 0.1, 0.7, "triangle");
			break;
		case "turn":
			tone(a, t, 523.25, 0.16, 0.35, "sine");
			tone(a, t + 0.09, 392, 0.12, 0.4, "sine");
			break;
		case "yourTurn":
			tone(a, t, 659.25, 0.2, 0.4, "triangle");
			tone(a, t + 0.11, 880, 0.2, 0.45, "triangle");
			tone(a, t + 0.22, 1318.5, 0.16, 0.6, "sine");
			break;
		case "chat":
			tone(a, t, 987.77, 0.14, 0.12, "sine");
			tone(a, t + 0.07, 1318.5, 0.12, 0.16, "sine");
			break;
		case "sparring":
			tone(a, t, 196, 0.22, 0.5, "sawtooth");
			tone(a, t, 207.65, 0.12, 0.5, "sawtooth");
			break;
	}
}
