import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import { type Audio, audio as audioMesa, envelope, hasFreeSlot, random } from "./audio";
import { playSample, SAMPLES } from "./samples";

/**
 * **The table sounds** (H6): shuffle, draw, tap, play to the battlefield, move
 * (samples from `samples/`, with the synthesized sound as backup) and passing
 * the turn, "your turn", messages and the sparring ghost (synthesized with Web
 * Audio, without files). Which sound goes with each event is decided by
 * `eventSound` (pure, with a test); each kind has its switch in Settings >
 * Table. The dice sounds, in `dice/`.
 */
export type TableSound =
	| "barajar"
	| "robar"
	| "girar"
	| "jugar"
	| "mover"
	| "turno"
	| "tuTurno"
	| "chat"
	| "sparring";

/** Which Settings > Table switch each sound belongs to. */
export const SOUND_GROUP: Record<TableSound, "cartas" | "turno" | "chat"> = {
	barajar: "cartas",
	robar: "cartas",
	girar: "cartas",
	jugar: "cartas",
	mover: "cartas",
	turno: "turno",
	tuTurno: "turno",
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
	const c = ev.cambio;
	if (c.tipo === "sparring") return "sparring";
	if (c.tipo === "restaurar") return c.deshecho === null ? "barajar" : null;
	if (c.tipo !== "accion") return null;
	// What was done by another player sounds like what was done.
	const a = c.accion.que === "porJugador" ? c.accion.accion : c.accion;
	switch (a.que) {
		case "robar":
			return "robar";
		case "barajar":
		case "mulligan":
		case "barajarTodoDentro":
		case "todoAlFondoAlAzar":
			return "barajar";
		case "girar":
		case "enderezarTodo":
			return "girar";
		case "mover":
			return a.a.zona.tipo === "de" && a.a.zona.zona === "campo" ? "jugar" : "mover";
		case "crearFicha":
		case "copiaFicha":
		case "jugarBocaAbajo":
			return "jugar";
		case "pasarTurno":
		case "saltarTurno":
			return me !== null && active === me ? "tuTurno" : "turno";
		case "chat":
		case "aviso":
			// What I write does not notify me.
			return ev.actor.tipo === "jugador" && ev.actor.id === me ? null : "chat";
		default:
			return null;
	}
}

const audio = (group: "cartas" | "turno" | "chat"): Audio | null =>
	audioMesa((m) =>
		group === "cartas" ? m.sonidoCartas : group === "turno" ? m.sonidoTurno : m.sonidoChat,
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
	o.connect(envelope(a.ctx, t, peak, duration)).connect(a.salida);
	o.start(t);
	o.stop(t + duration + 0.05);
}

/** A paper click: band-pass filtered noise. */
function paperSound(a: Audio, t: number, hz: number, q: number, peak: number, duration: number) {
	const f = a.ctx.createBufferSource();
	f.buffer = a.ruido;
	f.playbackRate.value = random(0.8, 1.25);
	const b = a.ctx.createBiquadFilter();
	b.type = "bandpass";
	b.frequency.value = hz * random(0.9, 1.1);
	b.Q.value = q;
	f.connect(b)
		.connect(envelope(a.ctx, t, peak, duration))
		.connect(a.salida);
	f.start(t);
	f.stop(t + duration + 0.03);
}

/** A short, low thud (a card on the table). */
function hit(a: Audio, t: number, hz: number, peak: number) {
	const o = a.ctx.createOscillator();
	o.type = "sine";
	o.frequency.setValueAtTime(hz, t);
	o.frequency.exponentialRampToValueAtTime(hz * 0.55, t + 0.06);
	o.connect(envelope(a.ctx, t, peak, 0.08)).connect(a.salida);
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
	if (s === "barajar" && playSample(a, SAMPLES.barajar, { t, volumen: 0.8 })) return;
	if (s === "robar" && playSample(a, SAMPLES.robar, { t, volumen: 0.7 })) return;
	if (s === "girar" && playSample(a, SAMPLES.girar, { t, volumen: 0.6 })) return;
	if (s === "jugar" && playSample(a, SAMPLES.jugar, { t, volumen: 0.9 })) return;
	if (s === "mover" && playSample(a, SAMPLES.mover, { t, volumen: 0.45 })) return;
	switch (s) {
		case "barajar":
			// A fan of accelerating clicks, like cards coming together.
			for (let i = 0; i < 14; i++) {
				paperSound(a, t + (i / 14) ** 0.8 * 0.5, random(2600, 4200), 1.4, random(0.12, 0.22), 0.04);
			}
			break;
		case "robar":
			paperSound(a, t, 2200, 0.8, 0.28, 0.1);
			paperSound(a, t + 0.05, 4200, 1.5, 0.12, 0.05);
			break;
		case "girar":
			paperSound(a, t, 1500, 1.1, 0.2, 0.05);
			hit(a, t + 0.03, 240, 0.12);
			break;
		case "jugar":
			paperSound(a, t, 3000, 1.2, 0.3, 0.04);
			hit(a, t, 170, 0.4);
			break;
		case "mover":
			paperSound(a, t, 2800, 1.2, 0.16, 0.035);
			break;
		case "turno":
			tone(a, t, 523.25, 0.16, 0.35, "sine");
			tone(a, t + 0.09, 392, 0.12, 0.4, "sine");
			break;
		case "tuTurno":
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
