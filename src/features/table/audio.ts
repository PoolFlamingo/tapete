import { useUi } from "@/stores/ui-store";

/**
 * **El audio de la mesa**: un solo contexto de Web Audio (con compresor y el
 * volumen de Ajustes > Mesa) y un trozo de ruido que comparten los sonidos de
 * los dados (`dados/sonidos.ts`) y los del resto de la mesa (`sonidos.ts`).
 * Suena solo con el interruptor del tipo encendido, con volumen y con la
 * ventana a la vista.
 */

let context: AudioContext | null = null;
/** El equipo no deja crear el audio: la mesa sigue, sin sonido. */
let noAudio = false;
let output: GainNode | null = null;
let noise: AudioBuffer | null = null;
/** Para no saturar: como mucho tantos sonidos por cada 100 ms. */
const MAX_HITS = 14;
let rateWindow = { desde: 0, golpes: 0 };

export type Audio = { ctx: AudioContext; salida: GainNode; ruido: AudioBuffer };

/** El audio, si el tipo de sonido está encendido y se puede sonar (`null`: no suena). */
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
			// Sin salida de audio (o sin permiso para usarla) el constructor falla.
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
		// El navegador no deja sonar hasta el primer gesto: se reanuda con él.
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

/** Un número al azar entre `a` y `b` (solo para variar el sonido: no decide nada). */
export const random = (a: number, b: number) => a + Math.random() * (b - a);

/** Una envolvente de golpe: sube en 2 ms y se apaga en `dura` s. */
export function envelope(ctx: AudioContext, t: number, peak: number, duration: number): GainNode {
	const g = ctx.createGain();
	g.gain.setValueAtTime(0.0001, t);
	g.gain.linearRampToValueAtTime(peak, t + 0.002);
	g.gain.exponentialRampToValueAtTime(0.0001, t + duration);
	return g;
}
