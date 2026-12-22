import { type Audio, random, audio as tableAudio } from "./audio";

/**
 * **The table's sound samples**: cards (`card-*`) and dice (`die-*`, `dice-*`)
 * from Kenney's "Casino Audio" pack (CC0; see `samples/`). They go as WAV inside
 * the application and are loaded only when needed, each in its own chunk
 * (`?inline`: the CSP does not let `fetch` read the app's own files, so they are
 * decoded from the module itself). While one is not ready (the first time, or if
 * it fails), `playSample` returns `false` and the usual synthesized sound plays.
 */
const SLIDES = [
	"card-slide-1",
	"card-slide-2",
	"card-slide-3",
	"card-slide-4",
	"card-slide-5",
	"card-slide-6",
	"card-slide-7",
	"card-slide-8",
] as const;

export const SAMPLES = {
	shuffle: ["card-shuffle", "card-fan-1", "card-fan-2"],
	draw: SLIDES,
	tap: ["card-shove-1", "card-shove-4"],
	play: ["card-place-1", "card-place-2", "card-place-4"],
	move: SLIDES,
	flip: ["card-slide-2", "card-slide-5", "card-slide-7"],
	dieHit: ["die-throw-1", "die-throw-3", "die-throw-4", "dice-throw-2"],
	diceShake: ["dice-shake-1", "dice-shake-2", "dice-shake-3"],
} as const;

const LOADERS = import.meta.glob<string>("./samples/*.wav", {
	query: "?inline",
	import: "default",
});

const buffers = new Map<string, AudioBuffer>();
const loadingSamples = new Set<string>();

/** Whether there is a file with that name (for the test: no typos in `SAMPLES`). */
export const sampleExists = (name: string) => `./samples/${name}.wav` in LOADERS;

/** The bytes of a base64 `data:` URL. */
export function bytesOf(url: string): ArrayBuffer {
	const text = atob(url.slice(url.indexOf(",") + 1));
	const bytes = new Uint8Array(text.length);
	for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
	return bytes.buffer;
}

/** Starts loading and decoding these samples (not those already there or that failed). */
export function preload(ctx: AudioContext, names: readonly string[]) {
	for (const name of names) {
		const loader = LOADERS[`./samples/${name}.wav`];
		if (!loader || buffers.has(name) || loadingSamples.has(name)) continue;
		loadingSamples.add(name);
		void loader()
			.then((url) => ctx.decodeAudioData(bytesOf(url)))
			.then((b) => buffers.set(name, b))
			// Without a sample the synthesized one plays: not retried (`pendientes` leaves it marked).
			.catch(() => undefined);
	}
}

/** Loads the samples of the sounds that are on when opening the table. */
export function preloadSamples() {
	const cards = tableAudio((m) => m.cardSounds);
	if (cards) {
		for (const g of ["shuffle", "draw", "tap", "play", "move", "flip"] as const) {
			preload(cards.ctx, SAMPLES[g]);
		}
	}
	const dice = tableAudio((m) => m.diceSounds);
	if (dice) {
		preload(dice.ctx, SAMPLES.dieHit);
		preload(dice.ctx, SAMPLES.diceShake);
	}
}

/**
 * Plays one of these samples (at random among those already loaded) at instant
 * `t`, with a slightly varying pitch. `desde` and `dura` play only a piece, with
 * the tail fading out. `false` if none is ready yet.
 */
export function playSample(
	a: Audio,
	names: readonly string[],
	o: { t: number; volume: number; tone?: number; from?: number; lasts?: number },
): boolean {
	preload(a.ctx, names);
	const lists = names.filter((n) => buffers.has(n));
	const buffer = buffers.get(lists[Math.floor(Math.random() * lists.length)] ?? "");
	if (!buffer) return false;
	const source = a.ctx.createBufferSource();
	source.buffer = buffer;
	source.playbackRate.value = o.tone ?? random(0.96, 1.05);
	const gain = a.ctx.createGain();
	gain.gain.setValueAtTime(o.volume, o.t);
	if (o.lasts !== undefined) {
		gain.gain.setValueAtTime(o.volume, o.t + Math.max(0, o.lasts - 0.08));
		gain.gain.linearRampToValueAtTime(0, o.t + o.lasts);
	}
	source.connect(gain).connect(a.output);
	source.start(o.t, o.from ?? 0, o.lasts);
	return true;
}
