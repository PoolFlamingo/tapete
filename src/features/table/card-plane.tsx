import { type ReactNode, type RefObject, useLayoutEffect, useMemo, useRef } from "react";
import type { CardId } from "@/bindings/CardId";
import type { ImageRef } from "@/bindings/ImageRef";
import type { TableWidth } from "@/lib/image-url";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import {
	BURY_MS,
	type CardFx,
	COMMANDER_LAND_MS,
	EXILE_MS,
	FRESH_MS,
	GLEAM_MS,
	LAND_MS,
	MINT_MS,
	SLIDE_MS,
	useCardFx,
} from "./card-fx";
import { CardImage } from "./card-image";
import { FLIP_PERSPECTIVE } from "./depth";
import { useNoAnimations } from "./fps";

/**
 * **The plane of a card**: the layer that turns over, lands, appears or darkens when something
 * happens to it (`card-fx.ts`).
 *
 * 🛑 **A single plane, never two faces back to back.** WebKitGTK without acceleration does not
 * composite in 3D: with `transform-style: preserve-3d` and `backface-visibility` it flattens each
 * face separately and the card disappears (the CSS dice had to be rewritten because of it). Here
 * the card turns to its edge with the old side on top, the old side is removed while nothing can
 * be seen, and it goes on from the other edge with the new one.
 *
 * 🛑 **Its own layer.** The place (`useFlip`), the tapping and the lean of the hand each have
 * their `transform` in other layers: sharing one would straighten a tapped card in mid-turn.
 *
 * Nothing waits for it: the card is already in its new state and can be used, and a new effect
 * cancels the one in progress and starts from the current state.
 */

/** The moment of the turn when the card is on its edge and the side changes. */
const EDGE = 0.45;
/** How much it lifts off the playmat halfway through. */
const FLIP_LIFT = 1.06;
/** The longest the new side's image is waited for before turning. */
const IMAGE_WAIT_MS = 250;
/** How high the card is while it arrives. */
const LAND_LIFT = 1.06;
const COMMANDER_LIFT = 1.14;
const HALO_MS = 620;
const OUT = "cubic-bezier(.2,.8,.3,1)";

const turned = (degrees: number, scale: number) =>
	`perspective(${FLIP_PERSPECTIVE}px) rotateY(${degrees}deg) scale(${scale})`;

/** The turn of the plane: to its edge, and from the opposite edge to the front. */
export function flipKeyframes(): Keyframe[] {
	return [
		{ transform: turned(0, 1), easing: "ease-in" },
		{ transform: turned(90, FLIP_LIFT), offset: EDGE },
		{ transform: turned(-90, FLIP_LIFT), offset: EDGE, easing: OUT },
		{ transform: turned(0, 1) },
	];
}

/** The old side is on top until the edge, and not a moment longer. */
const PAST_SIDE: Keyframe[] = [
	{ opacity: 1 },
	{ opacity: 1, offset: EDGE },
	{ opacity: 0, offset: EDGE },
	{ opacity: 0 },
];
/** The light leaves the card as it turns away from it: most of the depth comes from here. */
const SHADE: Keyframe[] = [
	{ opacity: 0, easing: "ease-in" },
	{ opacity: 0.5, offset: EDGE, easing: "ease-out" },
	{ opacity: 0 },
];

type Parts = { past: HTMLElement | null; shade: HTMLElement | null };

/** A gleam crosses the card from side to side. */
const GLEAM: Keyframe[] = [{ transform: "translateX(-110%)" }, { transform: "translateX(110%)" }];

/**
 * When the gleam of a card starts, from the moment of the event: when it touches the playmat, or
 * when the new face can be seen. `null`: it has none. `slide`: what it takes to arrive.
 */
export function gleamDelay(fx: Pick<CardFx, "flip" | "land" | "delay">, slide: number) {
	const { flip, land } = fx;
	if (!land && flip?.kind !== "transform") return null;
	const seen = flip ? fx.delay + flip.duration * 0.6 : 0;
	const down = land ? slide + landingMs(land) * 0.8 + land.gleam : 0;
	return Math.max(seen, down);
}

const landingMs = (land: { commander: boolean }) => (land.commander ? COMMANDER_LAND_MS : LAND_MS);

/** Turns a plane over: it, its old side and its shade, on the same clock. */
export function turnOver(
	plane: HTMLElement,
	{ past, shade }: Parts,
	timing: { duration: number; delay: number },
): Animation[] {
	const on: Animation[] = [plane.animate(flipKeyframes(), { ...timing, fill: "backwards" })];
	if (past) on.push(past.animate(PAST_SIDE, { ...timing, fill: "both" }));
	if (shade) on.push(shade.animate(SHADE, timing));
	return on;
}

/**
 * Runs `go` when the image of the new side is ready, so that the card never turns to an empty
 * face; if it takes too long, it turns anyway. Returns how to give up.
 */
export function whenImageReady(plane: HTMLElement, go: () => void): () => void {
	const img = [...plane.querySelectorAll("img")].find((i) => !i.closest("[data-past-side]"));
	if (!img || (img.complete && img.naturalWidth > 0)) {
		go();
		return () => {};
	}
	let waiting = true;
	const once = () => {
		if (!waiting) return;
		waiting = false;
		clearTimeout(timer);
		go();
	};
	const timer = setTimeout(once, IMAGE_WAIT_MS);
	img.decode().then(once, once);
	return () => {
		waiting = false;
		clearTimeout(timer);
	};
}

/** The old side of a card and the shade, over its image (and under its badges). */
export function PastSide({
	image,
	width,
	past,
	shade,
}: {
	image: ImageRef;
	width: TableWidth;
	past: RefObject<HTMLDivElement | null>;
	shade: RefObject<HTMLDivElement | null>;
}) {
	return (
		<>
			<div ref={past} data-past-side="" className="pointer-events-none absolute inset-0">
				<CardImage image={image} width={width} />
			</div>
			<div
				ref={shade}
				className="pointer-events-none absolute inset-0 rounded-card bg-black opacity-0"
			/>
		</>
	);
}

/**
 * The effects of a card, for whoever paints it. `plane` goes on the layer that holds the whole
 * card, `over` right after its image, and `under` and `above` before and after the card itself. `still`: it did not
 * come sliding (it was dropped by hand where it is), so it settles at once.
 */
export function useCardPlane(
	id: CardId | null,
	width: TableWidth,
	still = false,
): {
	plane: RefObject<(HTMLDivElement & HTMLSpanElement) | null>;
	under: ReactNode;
	over: ReactNode;
	above: ReactNode;
} {
	const latest = useCardFx((s) => (id === null ? undefined : s[id]));
	const calm = useNoAnimations();
	const shadows = useUi((s) => s.table.shadows);
	// An effect that is painted late (another board is opened, a remount) is not played.
	const fx = useMemo<CardFx | null>(
		() => (latest && !calm && performance.now() - latest.at < FRESH_MS ? latest : null),
		[latest, calm],
	);
	const player = fx?.player ?? null;
	const color = useTable((s) => (player === null ? undefined : s.players[player]?.color));
	const plane = useRef<HTMLDivElement & HTMLSpanElement>(null);
	const past = useRef<HTMLDivElement>(null);
	const shade = useRef<HTMLDivElement>(null);
	const sweep = useRef<HTMLDivElement>(null);
	const tint = useRef<HTMLDivElement>(null);
	const drop = useRef<HTMLDivElement>(null);
	const halo = useRef<HTMLDivElement>(null);
	const isStill = useRef(still);
	isStill.current = still;

	useLayoutEffect(() => {
		const el = plane.current;
		if (!fx || !el) return;
		const on: Animation[] = [];
		let giveUp = () => {};
		const slide = isStill.current ? 0 : SLIDE_MS;
		const gleam = gleamDelay(fx, slide);
		const flip = fx.flip;
		if (flip || gleam !== null) {
			giveUp = whenImageReady(el, () => {
				if (flip) {
					on.push(
						...turnOver(
							el,
							{ past: past.current, shade: shade.current },
							{ duration: flip.duration, delay: fx.delay },
						),
					);
				}
				// Turning over hides or shows something; transforming makes it another thing, and
				// landing puts it in play: a gleam crosses it.
				if (gleam !== null && sweep.current) {
					on.push(
						sweep.current.animate(GLEAM, {
							duration: GLEAM_MS,
							delay: gleam,
							easing: "ease-in-out",
						}),
					);
				}
			});
		}
		if (fx.land) {
			const settle = landingMs(fx.land);
			const total = slide + settle;
			const lift = fx.land.commander ? COMMANDER_LIFT : LAND_LIFT;
			const held = slide / total;
			// It arrives lifted and comes down to the playmat, without bouncing.
			on.push(
				el.animate(
					[{ scale: lift }, { scale: lift, offset: held, easing: "ease-in" }, { scale: 1 }],
					{ duration: total },
				),
			);
			if (drop.current) {
				on.push(
					drop.current.animate(
						[{ opacity: 1 }, { opacity: 1, offset: held, easing: "ease-in" }, { opacity: 0 }],
						{ duration: total },
					),
				);
			}
			if (halo.current) {
				on.push(
					halo.current.animate(
						[
							{ opacity: 0.95, scale: 0.98 },
							{ opacity: 0, scale: 1.4 },
						],
						{ duration: HALO_MS, delay: total * 0.9, easing: OUT },
					),
				);
			}
		}
		if (fx.mint) {
			on.push(
				el.animate(
					[
						{ opacity: 0, scale: 0.7 },
						{ opacity: 1, scale: 1 },
					],
					{ duration: MINT_MS, delay: fx.delay, easing: OUT, fill: "backwards" },
				),
			);
		}
		if (tint.current) {
			on.push(
				tint.current.animate(
					[
						{ opacity: 0 },
						{ opacity: fx.tint === "exile" ? 0.85 : 0.65, offset: 0.5 },
						{ opacity: 0 },
					],
					{ duration: fx.tint === "exile" ? EXILE_MS : BURY_MS },
				),
			);
		}
		return () => {
			giveUp();
			for (const a of on) a.cancel();
		};
	}, [fx]);

	return {
		plane,
		under:
			fx?.land && shadows ? (
				<div
					ref={drop}
					className="pointer-events-none absolute inset-0 rounded-card opacity-0 shadow-[0_14px_22px_2px_rgba(0,0,0,0.5)]"
				/>
			) : null,
		over: fx ? (
			<>
				{fx.flip && (
					<PastSide key={fx.at} image={fx.flip.from} width={width} past={past} shade={shade} />
				)}
				{(fx.land || fx.flip?.kind === "transform") && (
					<div className="pointer-events-none absolute inset-0 overflow-hidden rounded-card">
						<div
							ref={sweep}
							className="absolute inset-0 [transform:translateX(-110%)] bg-[linear-gradient(110deg,transparent_25%,rgba(255,255,255,0.55)_50%,transparent_75%)]"
						/>
					</div>
				)}
				{fx.tint && (
					<div
						ref={tint}
						className={`pointer-events-none absolute inset-0 rounded-card opacity-0 ${fx.tint === "exile" ? "bg-white" : "bg-black"}`}
					/>
				)}
			</>
		) : null,
		above: fx?.land?.commander ? (
			<div
				ref={halo}
				className="pointer-events-none absolute inset-0 rounded-card border-[3px] opacity-0"
				style={{ borderColor: color, boxShadow: `0 0 18px 2px ${color ?? "transparent"}` }}
			/>
		) : null,
	};
}

/**
 * On a small miniature a card is a few pixels wide and a turn would not be seen: whoever did
 * something rare to it (turning it over, a commander) is told by an outline in their colour
 * that fades out.
 */
export function MiniCue({ id }: { id: CardId }) {
	const fx = useCardFx((s) => {
		const x = s[id];
		return x && (x.flip || x.land?.commander) ? x : undefined;
	});
	const calm = useNoAnimations();
	const player = fx?.player ?? null;
	const color = useTable((s) => (player === null ? undefined : s.players[player]?.color));
	if (!fx || calm) return null;
	return (
		<span
			key={fx.at}
			aria-hidden
			className="pointer-events-none absolute -inset-0.5 block rounded-[3px] opacity-0 [animation:mini-cue_1100ms_ease-out]"
			style={{
				boxShadow: `0 0 0 2px ${color ?? "var(--primary)"}, 0 0 8px 1px ${color ?? "var(--primary)"}`,
			}}
		/>
	);
}
