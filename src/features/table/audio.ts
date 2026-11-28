import { useUi } from "@/stores/ui-store";

/**
 * **The table's audio**: a single Web Audio context (with a compressor and the
 * volume from Settings > Table) and a piece of noise shared by the dice sounds
 * (`dice/sounds.ts`) and those of the rest of the table (`sounds.ts`).
 * It only plays with the switch for its type on, with volume and with the window
 * visible.
 */

let context: AudioContext | null = null;
/** The machine does not allow creating the audio: the table goes on, without sound. */
let noAudio = false;
let output: GainNode | null = null;
let noise: AudioBuffer | null = null;
/** To avoid saturating: at most this many sounds per 100 ms. */
const MAX_HITS = 14;
let rateWindow = { desde: 0, golpes: 0 };

export type Audio = { ctx: AudioContext; salida: GainNode; ruido: AudioBuffer };

/** The audio, if the sound type is on and it can play (`null`: it does not play). */
export function audio(
	isOn: (m: ReturnType<typeof useUi.getState>["mesa"]) => boolean,
): Audio | null {
	const m = useUi.getState().mesa;
	if (!isOn(m) || m.volumen <= 0 || document.hidden) return null;
	if (noAudio) return null;
	if (!context) {
		const Ctx =
			window.AudioContext ??
			(window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
		if (!Ctx) return null;
		try {
			context = new Ctx();
		} catch {
			// Without an audio output (or without permission to use it) the constructor fails.
			noAudio = true;
			return null;
		}
		const compressor = context.createDynamicsCompressor();
		compressor.threshold.value = -14;
		compressor.ratio.value = 6;
		output = context.createGain();
		output.connect(compressor);
		compressor.connect(context.destination);
		noise = context.createBuffer(1, Math.floor(context.sampleRate * 0.25), context.sampleRate);
		const d = noise.getChannelData(0);
		for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
		// The browser does not allow sound until the first gesture: it is resumed with it.
		const resume = () => void context?.resume();
		window.addEventListener("pointerdown", resume);
		window.addEventListener("keydown", resume);
	}
	if (context.state === "suspended") void context.resume();
	if (!output || !noise) return null;
	output.gain.value = (m.volumen / 100) ** 1.6;
	return { ctx: context, salida: output, ruido: noise };
}

export function hasFreeSlot(ctx: AudioContext): boolean {
	const now = ctx.currentTime;
	if (now - rateWindow.desde > 0.1) rateWindow = { desde: now, golpes: 0 };
	if (rateWindow.golpes >= MAX_HITS) return false;
	rateWindow.golpes++;
	return true;
}

/** A random number between `a` and `b` (only to vary the sound: it decides nothing). */
export const random = (a: number, b: number) => a + Math.random() * (b - a);

/** A hit envelope: rises in 2 ms and fades out over `duration` s. */
export function envelope(ctx: AudioContext, t: number, peak: number, duration: number): GainNode {
	const g = ctx.createGain();
	g.gain.setValueAtTime(0.0001, t);
	g.gain.linearRampToValueAtTime(peak, t + 0.002);
	g.gain.exponentialRampToValueAtTime(0.0001, t + duration);
	return g;
}
