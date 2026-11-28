import type { Audio } from "../audio";
import { audio as audioMesa, envelope, hasFreeSlot, random } from "../audio";
import { playSample, SAMPLES } from "../samples";

/**
 * **The dice and coin sounds**: a die's hit and the shaking are real samples
 * (`samples.ts`); if they are not loaded yet, a filtered noise click with a
 * "knock" of the body plays. The coin is still synthesized with the Web Audio
 * API (without files): a few metallic partials that fade out. Each hit is a bit
 * different, and in 3D they sound when and with the force with which the dice
 * collide in the physics. The sound's randomness is not the game's
 * (`Math.random`): it decides nothing.
 *
 * They play with "Dice and coin sounds" on and the volume from
 * Settings > Table, and not with the window hidden.
 */

const audio = (): Audio | null => audioMesa((m) => m.sonidoDados);

/** A die hitting the table or another die; `force` from 0 to 1. */
export function dieHit(force: number, delay = 0) {
	const a = audio();
	if (!a || !hasFreeSlot(a.ctx)) return;
	const { ctx, salida: output, ruido: noise } = a;
	const t = ctx.currentTime + Math.max(0, delay);
	const f = Math.min(1, Math.max(0, force));
	const peak = 0.12 + 0.75 * f;
	if (
		playSample(a, SAMPLES.golpeDado, { t, volumen: 0.1 + 0.9 * f ** 0.7, tono: random(0.92, 1.1) })
	) {
		return;
	}
	// The click of the resin.
	const source = ctx.createBufferSource();
	source.buffer = noise;
	source.playbackRate.value = random(0.85, 1.2);
	const bandFilter = ctx.createBiquadFilter();
	bandFilter.type = "bandpass";
	bandFilter.frequency.value = random(2400, 4200);
	bandFilter.Q.value = random(1.2, 2.2);
	const e1 = envelope(ctx, t, peak, random(0.05, 0.09));
	source.connect(bandFilter).connect(e1).connect(output);
	source.start(t);
	source.stop(t + 0.12);
	// The "knock" of the die's body.
	const oscillator = ctx.createOscillator();
	oscillator.type = "triangle";
	oscillator.frequency.setValueAtTime(random(780, 1250), t);
	oscillator.frequency.exponentialRampToValueAtTime(random(520, 700), t + 0.04);
	const e2 = envelope(ctx, t, peak * 0.45, 0.045);
	oscillator.connect(e2).connect(output);
	oscillator.start(t);
	oscillator.stop(t + 0.06);
	// And something of the table, low and short.
	const table = ctx.createBufferSource();
	table.buffer = noise;
	const lowFilter = ctx.createBiquadFilter();
	lowFilter.type = "lowpass";
	lowFilter.frequency.value = 320;
	const e3 = envelope(ctx, t, peak * 0.7 * f, 0.07);
	table.connect(lowFilter).connect(e3).connect(output);
	table.start(t);
	table.stop(t + 0.1);
}

/** A coin that hits and rings; `force` from 0 to 1. */
export function coinHit(force: number, delay = 0) {
	const a = audio();
	if (!a || !hasFreeSlot(a.ctx)) return;
	const { ctx, salida: output, ruido: noise } = a;
	const t = ctx.currentTime + Math.max(0, delay);
	const f = Math.min(1, Math.max(0, force));
	const base = random(1900, 2500);
	const peak = 0.06 + 0.3 * f;
	for (const [mult, amp, duration] of [
		[1, 1, 0.9],
		[2.76, 0.55, 0.6],
		[5.4, 0.35, 0.38],
		[8.93, 0.2, 0.22],
	] as const) {
		const o = ctx.createOscillator();
		o.frequency.value = base * mult * random(0.995, 1.005);
		const e = envelope(ctx, t, peak * amp, duration * (0.35 + 0.65 * f));
		o.connect(e).connect(output);
		o.start(t);
		o.stop(t + duration + 0.05);
	}
	const click = ctx.createBufferSource();
	click.buffer = noise;
	const highFilter = ctx.createBiquadFilter();
	highFilter.type = "highpass";
	highFilter.frequency.value = 5000;
	const e = envelope(ctx, t, peak * 0.8, 0.02);
	click.connect(highFilter).connect(e).connect(output);
	click.start(t);
	click.stop(t + 0.04);
}

/** The thumb flipping the coin: a short "ting". */
export function tossCoin(delay = 0) {
	coinHit(0.45, delay);
}

/** The dice in the hand before being released (for the levels without physics). */
export function shakeDice(count: number, duration = 0.45) {
	const a = audio();
	if (!a) return;
	const length = Math.max(0.4, duration);
	const t = a.ctx.currentTime;
	// A piece of the sample of dice shaking in the hand.
	if (playSample(a, SAMPLES.agitarDados, { t, volumen: 0.55, desde: random(0, 0.2), dura: length }))
		return;
	const n = Math.min(10, 3 + count * 2);
	for (let i = 0; i < n; i++) dieHit(random(0.08, 0.25), (i / n) * duration + random(0, 0.03));
}
