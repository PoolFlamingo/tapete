import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { useLang } from "@/components/language-provider";
import { useUi } from "@/stores/ui-store";

/** Por debajo de esto, la mesa va a trompicones. */
const MIN_FPS = 30;
/** Cuántos segundos seguidos por debajo antes de ofrecer bajar la calidad. */
const SLOW_SECONDS = 120;

/** Llama a `alMedir` cada segundo con los fotogramas pintados en él. */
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
 * **Contador de fotogramas** (Ajustes > Mesa), en una esquina: cuántos
 * fotogramas pinta la vista web por segundo. Para ver si la mesa va fluida
 * con muchas cartas o con la calidad alta.
 */
export function FpsCounter() {
	const active = useUi((s) => s.mesa.fps);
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
 * Si la mesa va a menos de 30 fps durante 2 minutos seguidos y no está ya en
 * lo mínimo, ofrece el modo rendimiento (una vez por partida). Una ventana
 * oculta no pinta: esos segundos no cuentan.
 */
export function FpsWatcher() {
	const { t } = useLang();
	const slowCount = useRef(0);
	const notified = useRef(false);
	useEverySecond(true, (fps) => {
		if (document.hidden || notified.current) return;
		slowCount.current = fps < MIN_FPS ? slowCount.current + 1 : 0;
		if (slowCount.current < SLOW_SECONDS) return;
		const m = useUi.getState().mesa;
		if (m.calidad === 146 && !m.sombras && !m.efecto3d && m.reducirAnimaciones) return;
		notified.current = true;
		toast(t("The table is running slowly on this computer."), {
			duration: 15_000,
			action: {
				label: t("Lower the quality"),
				onClick: () => useUi.getState().setMesa(PERFORMANCE_MODE),
			},
		});
	});
	return null;
}

/** Todo lo de la mesa al mínimo (Ajustes > Mesa > Modo rendimiento). */
export const PERFORMANCE_MODE = {
	calidad: 146,
	sombras: false,
	efecto3d: false,
	reducirAnimaciones: true,
	panelEstado: false,
} as const;

/** Si hay que ahorrarse las animaciones: lo pide el ajuste o el sistema. */
export function useNoAnimations(): boolean {
	const setting = useUi((s) => s.mesa.reducirAnimaciones);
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
