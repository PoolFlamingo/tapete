import { useEffect } from "react";
import {
	type Box,
	boxBetween,
	type Corners,
	clipOf,
	cornersOnTheWay,
	inLine,
	movesOf,
} from "@/lib/tab-slide";
import { useUi } from "@/stores/ui-store";

/**
 * **The highlight of the chosen tab slides from the previous one**, in every tab bar and
 * segmented control of the app. Mounted once in `main.tsx`, like `native-tooltips.tsx`: a new
 * `ToggleGroup` or `TabsList` is born with it, without writing anything, and `components/ui/`
 * (read-only) is not touched. Other tabs that are a single piece ask for it with
 * `data-sliding-tabs` on their group.
 *
 * How it works:
 *
 * - Which tab is active is said by ARIA (`aria-checked`, `aria-selected`), not by `data-state`,
 *   which a tooltip overrides (see the segmented control in `index.css`). An observer sees one
 *   tab turn off and another turn on in the same change, before it is painted.
 * - While it slides, a **copy of the group with everything lit** lies on top, clipped to the shape
 *   of a tab, and what moves is the clip. So the labels change colour exactly where the edge of
 *   the highlight passes: none is ever unreadable, and neither the separators nor the tint of the
 *   other tabs show through.
 * - 🛑 **At rest there is nothing**: the copy is thrown away and each tab paints itself, as the
 *   theme and the skin say. Nothing to measure again when the window changes size.
 * - A new choice in mid-way starts from where the highlight is.
 *
 * 🛑 Only where it looks right. A group that wraps changes at once (`inLine`), and so do the tabs
 * that are separate buttons, each with its own frame (the life screen and the hand of the phone):
 * a highlight jumping between frames looks broken.
 *
 * Without movement if the system asks for it or, at the table, with its «Reduce animations».
 */
const SLIDE_MS = 220;
const EASING = "cubic-bezier(.3,.7,.2,1)";
const GROUPS = '[data-slot="toggle-group"], [data-slot="tabs-list"], [data-sliding-tabs]';
const TABS = '[data-slot="toggle-group-item"], [role="radio"], [role="tab"]';

type Slide = { copy: HTMLElement; from: Box; to: Box; animations: Animation[]; frame: number };

const isCalm = () => {
	const ui = useUi.getState();
	return (
		(ui.view === "table" && ui.table.reduceMotion) ||
		(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false)
	);
};

function boxIn(group: Element, item: Element): Box {
	const g = group.getBoundingClientRect();
	const r = item.getBoundingClientRect();
	return { left: r.left - g.left, top: r.top - g.top, width: r.width, height: r.height };
}

/** The part of a tab that its highlight fills: a frame of another colour is painted over it. */
function filledBox(group: Element, item: Element, look: Look): Box {
	const box = boxIn(group, item);
	if (!isFilled(look) || isTransparent(look.borderColor)) return box;
	return {
		left: box.left + item.clientLeft,
		top: box.top + item.clientTop,
		width: item.clientWidth,
		height: item.clientHeight,
	};
}

/** How a tab ends up looking, without waiting for the transitions it may have. */
function settledLook(el: HTMLElement) {
	const previous = el.style.transition;
	el.style.transition = "none";
	const c = getComputedStyle(el);
	const corners: Corners = [
		c.borderTopLeftRadius,
		c.borderTopRightRadius,
		c.borderBottomRightRadius,
		c.borderBottomLeftRadius,
	];
	const look = {
		color: c.color,
		backgroundColor: c.backgroundColor,
		backgroundImage: c.backgroundImage,
		borderColor: c.borderColor,
		corners,
	};
	el.style.transition = previous;
	return look;
}

type Look = ReturnType<typeof settledLook>;

const isTransparent = (color: string) =>
	color === "transparent" || /^rgba\(.*,\s*0\)$/.test(color) || /\/\s*0\)$/.test(color);

/** With a background, the highlight is a surface; without one (the line under the deck's tabs), it is the border. */
const isFilled = (look: Look) =>
	look.backgroundImage !== "none" || !isTransparent(look.backgroundColor);

/** The group with all its tabs lit, to lie on top of it. */
function litCopy(group: HTMLElement, look: Look): HTMLElement {
	const copy = group.cloneNode(true) as HTMLElement;
	copy.setAttribute("aria-hidden", "true");
	copy.inert = true;
	for (const el of [copy, ...copy.querySelectorAll<HTMLElement>("[id], [data-tutorial]")]) {
		el.removeAttribute("id");
		el.removeAttribute("data-tutorial");
	}
	const { width, height } = group.getBoundingClientRect();
	Object.assign(copy.style, {
		position: "absolute",
		left: "0",
		top: "0",
		width: `${width}px`,
		height: `${height}px`,
		minWidth: "0",
		maxWidth: "none",
		margin: "0",
		pointerEvents: "none",
		animation: "none",
		background: look.backgroundColor,
		backgroundImage: look.backgroundImage,
		// Its border is painted by the group under it, and it is not lit.
		borderColor: "transparent",
		backgroundClip: "border-box",
		boxShadow: "none",
		backdropFilter: "none",
	});
	for (const tab of copy.querySelectorAll<HTMLElement>(TABS)) {
		Object.assign(tab.style, {
			transition: "none",
			animation: "none",
			color: look.color,
			background: "transparent",
			// The separators must not cross the highlight.
			borderColor: isFilled(look) ? "transparent" : look.borderColor,
			boxShadow: "none",
			opacity: "1",
		});
	}
	return copy;
}

export function SlidingTabs() {
	useEffect(() => {
		const slides = new Map<Element, Slide>();

		const stop = (group: Element) => {
			const s = slides.get(group);
			if (!s) return;
			slides.delete(group);
			cancelAnimationFrame(s.frame);
			for (const a of s.animations) a.cancel();
			s.copy.remove();
		};

		const slide = (group: HTMLElement, from: HTMLElement, item: HTMLElement) => {
			const running = slides.get(group);
			const progress = running?.animations[0]?.effect?.getComputedTiming().progress ?? null;
			const midway =
				running && progress !== null ? boxBetween(running.from, running.to, progress) : null;
			stop(group);
			const [left, chosen] = [boxIn(group, from), boxIn(group, item)];
			if (left.width === 0 || chosen.width === 0 || !inLine(left, chosen)) return;

			const lit = settledLook(item);
			const start = midway ?? filledBox(group, from, lit);
			const end = filledBox(group, item, lit);
			const dim = settledLook(from);
			const size = group.getBoundingClientRect();
			const copy = litCopy(group, lit);
			group.after(copy);
			// Whatever the parent is positioned against, the copy goes exactly on top. And if putting
			// it there moved the group (a rule for the last child), it is not worth it.
			const [now, own] = [group.getBoundingClientRect(), copy.getBoundingClientRect()];
			if (Math.abs(now.left - size.left) > 0.5 || Math.abs(now.top - size.top) > 0.5) {
				copy.remove();
				return;
			}
			copy.style.left = `${now.left - own.left}px`;
			copy.style.top = `${now.top - own.top}px`;

			// One easing for the whole way (in the timing, not per keyframe): the corners round off on
			// leaving and take the shape of the new tab on arriving.
			const timing = { duration: SLIDE_MS, easing: EASING };
			const round = cornersOnTheWay(dim.corners, lit.corners);
			const at = (p: number, corners: Corners) => ({
				offset: p,
				clipPath: clipOf(size, boxBetween(start, end, p), corners),
			});
			const move = copy.animate(
				[at(0, dim.corners), at(0.15, round), at(0.9, round), at(1, lit.corners)],
				{ ...timing, fill: "forwards" },
			);
			// Underneath, both look like the ones that are not chosen: what is lit is the copy.
			const rest: Keyframe = {
				color: dim.color,
				backgroundColor: dim.backgroundColor,
				backgroundImage: "none",
				borderColor: dim.borderColor,
				boxShadow: "none",
			};
			const under = [item, from].map((el) => el.animate([rest, rest], timing));
			const s = { copy, from: start, to: end, animations: [move, ...under], frame: 0 };
			slides.set(group, s);
			// If what surrounds it moves, changes size or goes away meanwhile (a dialog that closes, a
			// panel that opens), the copy would be left floating out of place: it ends at once.
			const watch = () => {
				const [g, c] = [group.getBoundingClientRect(), copy.getBoundingClientRect()];
				const off = (a: number, b: number) => Math.abs(a - b) > 1;
				if (
					!group.isConnected ||
					off(g.left, c.left) ||
					off(g.top, c.top) ||
					off(g.width, c.width)
				) {
					stop(group);
					return;
				}
				s.frame = requestAnimationFrame(watch);
			};
			s.frame = requestAnimationFrame(watch);
			move.onfinish = () => {
				if (slides.get(group)?.copy === copy) stop(group);
			};
		};

		const observer = new MutationObserver((records) => {
			const moves = movesOf(
				records.map((r) => ({
					target: r.target as HTMLElement,
					before: r.oldValue,
					now: (r.target as Element).getAttribute(r.attributeName ?? ""),
				})),
				(e) => e.closest<HTMLElement>(GROUPS),
			);
			if (moves.length === 0) return;
			const calm = isCalm();
			for (const m of moves) {
				if (calm) stop(m.group);
				else slide(m.group, m.from, m.to);
			}
		});
		observer.observe(document.body, {
			subtree: true,
			attributes: true,
			attributeOldValue: true,
			attributeFilter: ["aria-checked", "aria-selected"],
		});
		return () => {
			observer.disconnect();
			for (const group of [...slides.keys()]) stop(group);
		};
	}, []);
	return null;
}
