import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { toast } from "sonner";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";

/** Below this, the table stutters. */
const MIN_FPS = 30;
/** How many consecutive seconds below before offering to lower the quality. */
const SLOW_SECONDS = 120;

/** Calls `onMeasure` every second with the frames painted during it. */
function useEverySecond(active: boolean, onMeasure: (fps: number) => void) {
	const measure = useRef(onMeasure);
	measure.current = onMeasure;
	useEffect(() => {
		if (!active) return;
		let frames = 0;
		let start = performance.now();
		let id = requestAnimationFrame(function step(now) {
			frames++;
			if (now - start >= 1000) {
				measure.current(Math.round((frames * 1000) / (now - start)));
				frames = 0;
				start = now;
			}
			id = requestAnimationFrame(step);
		});
		return () => cancelAnimationFrame(id);
	}, [active]);
}

/**
 * **Frame counter** (Settings > Table): how many frames the web view paints per second. To see
 * whether the table runs smoothly with many cards or at high quality. It is in the bar of the app,
 * on every screen, so that it covers nothing and is seen as soon as it is turned on (in a corner of
 * the table it was lost over the cards of the hand). On the phone, whose table has no bar, it
 * floats over everything (`floating`): on the left edge or, sideways, in the top corner, which the
 * seat bar leaves free.
 */
export function FpsCounter({ floating = false }: { floating?: boolean }) {
	const active = useUi((s) => s.table.fps);
	const [fps, setFps] = useState(0);
	useEverySecond(active, setFps);
	if (!active) return null;
	const counter = (
		<span
			className={cn(
				"pointer-events-none shrink-0 rounded-md bg-black/80 px-2 py-1 font-mono text-xs font-semibold text-lime-300 tabular-nums",
				floating &&
					"fixed top-1/3 left-0 z-[9999] rounded-l-none landscape:top-0 landscape:rounded-tr-none",
			)}
		>
			{fps || "–"} fps
		</span>
	);
	return floating ? createPortal(counter, document.body) : counter;
}

/**
 * If the table runs below 30 fps for 2 consecutive minutes and is not already at
 * the minimum, offers performance mode (once per game). A hidden window does not
 * paint: those seconds do not count.
 */
export function FpsWatcher() {
	const { t } = useLang();
	const slowCount = useRef(0);
	const notified = useRef(false);
	useEverySecond(true, (fps) => {
		if (document.hidden || notified.current) return;
		slowCount.current = fps < MIN_FPS ? slowCount.current + 1 : 0;
		if (slowCount.current < SLOW_SECONDS) return;
		const m = useUi.getState().table;
		if (m.quality === 146 && !m.shadows && !m.effect3d && m.reduceMotion) return;
		notified.current = true;
		toast(t("The table is running slowly on this computer."), {
			duration: 15_000,
			action: {
				label: t("Lower the quality"),
				onClick: () => useUi.getState().setTableSettings(PERFORMANCE_MODE),
			},
		});
	});
	return null;
}

/** Everything on the table at the minimum (Settings > Table > Performance mode). */
export const PERFORMANCE_MODE = {
	quality: 146,
	shadows: false,
	effect3d: false,
	reduceMotion: true,
	statusPanel: false,
} as const;

/** The same outside a component, at this moment. */
export function noAnimations(): boolean {
	return (
		useUi.getState().table.reduceMotion ||
		(typeof window !== "undefined" &&
			(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false))
	);
}

/** Whether to skip animations: the setting or the system asks for it. */
export function useNoAnimations(): boolean {
	const setting = useUi((s) => s.table.reduceMotion);
	const [system, setSystem] = useState(
		() => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false,
	);
	useEffect(() => {
		const mq = window.matchMedia?.("(prefers-reduced-motion: reduce)");
		if (!mq) return;
		const handleChange = () => setSystem(mq.matches);
		mq.addEventListener("change", handleChange);
		return () => mq.removeEventListener("change", handleChange);
	}, []);
	return setting || system;
}
