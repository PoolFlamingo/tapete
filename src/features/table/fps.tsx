import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { useLang } from "@/components/language-provider";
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
 * **Frame counter** (Settings > Table), in a corner: how many frames the web
 * view paints per second. To see whether the table runs smoothly with many cards
 * or at high quality.
 */
export function FpsCounter() {
	const active = useUi((s) => s.table.fps);
	const [fps, setFps] = useState(0);
	useEverySecond(active, setFps);
	if (!active) return null;
	return (
		<span className="pointer-events-none absolute bottom-1 left-1 z-[9000] rounded bg-black/70 px-1.5 font-mono text-[10px] text-lime-300 tabular-nums">
			{fps} fps
		</span>
	);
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
