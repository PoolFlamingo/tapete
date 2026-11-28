import { type Audio, audio as audioMesa, random } from "./audio";

/**
 * **Las muestras de sonido de la mesa**: cartas (`card-*`) y dados (`die-*`,
 * `dice-*`) del pack «Casino Audio» de Kenney (CC0; ver `muestras/`). Van
 * como WAV dentro de la aplicación y se cargan solo cuando hacen falta, cada
 * una en su trozo (`?inline`: la CSP no deja a `fetch` leer ficheros propios,
 * así que se decodifican desde el propio módulo). Mientras una no está lista
 * (la primera vez, o si falla), `tocar` devuelve `false` y suena el sonido
 * sintetizado de siempre.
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
	barajar: ["card-shuffle", "card-fan-1", "card-fan-2"],
	robar: SLIDES,
	girar: ["card-shove-1", "card-shove-4"],
	jugar: ["card-place-1", "card-place-2", "card-place-4"],
	mover: SLIDES,
	golpeDado: ["die-throw-1", "die-throw-3", "die-throw-4", "dice-throw-2"],
	agitarDados: ["dice-shake-1", "dice-shake-2", "dice-shake-3"],
} as const;

const LOADERS = import.meta.glob<string>("./samples/*.wav", {
	query: "?inline",
	import: "default",
});

const buffers = new Map<string, AudioBuffer>();
const loadingSamples = new Set<string>();

/** Si hay un fichero con ese nombre (para el test: nada de erratas en `MUESTRAS`). */
export const sampleExists = (name: string) => `./samples/${name}.wav` in LOADERS;

/** Los bytes de un `data:` URL en base64. */
export function bytesOf(url: string): ArrayBuffer {
	const text = atob(url.slice(url.indexOf(",") + 1));
	const bytes = new Uint8Array(text.length);
	for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
	return bytes.buffer;
}

/** Empieza a cargar y decodificar estas muestras (las que ya están o fallaron, no). */
export function preload(ctx: AudioContext, names: readonly string[]) {
	for (const name of names) {
		const loader = LOADERS[`./samples/${name}.wav`];
		if (!loader || buffers.has(name) || loadingSamples.has(name)) continue;
		loadingSamples.add(name);
		void loader()
			.then((url) => ctx.decodeAudioData(bytesOf(url)))
			.then((b) => buffers.set(name, b))
			// Sin muestra suena la sintetizada: no se reintenta (`pendientes` la deja marcada).
			.catch(() => undefined);
	}
}

/** Carga las muestras de los sonidos que están encendidos al abrir la mesa. */
export function preloadSamples() {
	const cards = audioMesa((m) => m.sonidoCartas);
	if (cards) {
		for (const g of ["barajar", "robar", "girar", "jugar", "mover"] as const) {
			preload(cards.ctx, SAMPLES[g]);
		}
	}
	const dice = audioMesa((m) => m.sonidoDados);
	if (dice) {
		preload(dice.ctx, SAMPLES.golpeDado);
		preload(dice.ctx, SAMPLES.agitarDados);
	}
}

/**
 * Toca una de estas muestras (al azar entre las que ya están cargadas) en el
 * instante `t`, con un tono que varía un poco. `desde` y `dura` tocan solo un
 * trozo, con la cola apagándose. `false` si ninguna está lista todavía.
 */
export function playSample(
	a: Audio,
	names: readonly string[],
	o: { t: number; volumen: number; tono?: number; desde?: number; dura?: number },
): boolean {
	preload(a.ctx, names);
	const lists = names.filter((n) => buffers.has(n));
	const buffer = buffers.get(lists[Math.floor(Math.random() * lists.length)] ?? "");
	if (!buffer) return false;
	const source = a.ctx.createBufferSource();
	source.buffer = buffer;
	source.playbackRate.value = o.tono ?? random(0.96, 1.05);
	const gain = a.ctx.createGain();
	gain.gain.setValueAtTime(o.volumen, o.t);
	if (o.dura !== undefined) {
		gain.gain.setValueAtTime(o.volumen, o.t + Math.max(0, o.dura - 0.08));
		gain.gain.linearRampToValueAtTime(0, o.t + o.dura);
	}
	source.connect(gain).connect(a.salida);
	source.start(o.t, o.desde ?? 0, o.dura);
	return true;
}
