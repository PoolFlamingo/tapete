import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useUi, type View } from "@/stores/ui-store";
import { applyFormFactor, cardPlacement, mobileSide, type Rect, WIDTH } from "./logic";
import { STEPS } from "./steps";

/** Lo que el foco sobresale de la zona (px). */
const PADDING = 6;

/** El rectángulo de la zona en pantalla, si está y se ve. */
function anchorRect(anchor: string | undefined): Rect | null {
	if (!anchor) return null;
	const el = document.querySelector(`[data-tutorial="${anchor}"]`);
	if (!el) return null;
	const r = el.getBoundingClientRect();
	if (r.width < 4 || r.height < 4) return null;
	return { x: r.left, y: r.top, w: r.width, h: r.height };
}

const close = () => useUi.getState().abrirTutorial(null);

/**
 * **El tutorial de una pantalla**: oscurece todo menos la zona de cada paso
 * y, al lado, una tarjeta que cuenta qué se puede hacer en ella. Sale solo la
 * primera vez que se entra en cada pantalla (`useTutorialInicial`) y el botón
 * de ayuda de la barra lo vuelve a abrir. Flechas o Intro para avanzar, Esc
 * para cerrar.
 */
export function Tutorial() {
	const view = useUi((s) => s.tutorial);
	if (!view) return null;
	return <Tour key={view} vista={view} />;
}

function Tour({ vista: view }: { vista: View }) {
	const { t } = useLang();
	const { tamano: size, tactil: touch } = useFormFactor();
	const mobile = size === "movil";
	const steps = useMemo(() => applyFormFactor(STEPS[view], touch), [view, touch]);
	const [i, setI] = useState(0);
	const [rect, setRect] = useState<Rect | null>(null);
	const [height, setHeight] = useState(200);
	const card = useRef<HTMLDivElement>(null);
	const nextNumber = useRef<HTMLButtonElement>(null);
	const step = steps[i];
	const last = i === steps.length - 1;

	// La zona se vuelve a medir al cambiar de paso, de tamaño o al moverse
	// algo (los paneles se pueden redimensionar).
	useLayoutEffect(() => {
		const measure = () => setRect(anchorRect(step?.ancla));
		const el = step?.ancla ? document.querySelector(`[data-tutorial="${step.ancla}"]`) : null;
		// En tableta y móvil la zona puede estar fuera de la pantalla (dentro de
		// un panel que se desplaza): se trae a la vista antes de medirla.
		if (touch) el?.scrollIntoView({ block: "center", inline: "nearest" });
		measure();
		const ro = new ResizeObserver(measure);
		if (el) ro.observe(el);
		window.addEventListener("resize", measure);
		return () => {
			ro.disconnect();
			window.removeEventListener("resize", measure);
		};
	}, [step?.ancla, size]);

	useLayoutEffect(() => {
		if (card.current) setHeight(card.current.offsetHeight);
	});

	useEffect(() => {
		nextNumber.current?.focus();
	}, [i]);

	useEffect(() => {
		// En captura y sin dejar pasar: con el tutorial abierto, las teclas
		// no llegan a la pantalla de debajo.
		const onKey = (e: KeyboardEvent) => {
			if (e.key === "Escape") close();
			else if (e.key === "ArrowRight") {
				if (last) close();
				else setI((n) => n + 1);
			} else if (e.key === "ArrowLeft") setI((n) => Math.max(0, n - 1));
			else return;
			e.preventDefault();
			e.stopPropagation();
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	}, [last]);

	if (!step) return null;
	const placement = cardPlacement(rect, height, window.innerWidth, window.innerHeight);
	const side = mobileSide(rect, window.innerHeight);
	const titleId = "tutorial-titulo";

	return createPortal(
		<div className="fixed inset-0 z-[100]" data-tutorial-capa="">
			{rect ? (
				<div
					aria-hidden
					className="pointer-events-none absolute rounded-[14px] ring-2 ring-primary transition-all duration-200"
					style={{
						left: rect.x - PADDING,
						top: rect.y - PADDING,
						width: rect.w + 2 * PADDING,
						height: rect.h + 2 * PADDING,
						boxShadow: "0 0 0 9999px rgb(0 0 0 / 0.6)",
					}}
				/>
			) : (
				<div aria-hidden className="absolute inset-0 bg-black/60" />
			)}
			<div
				ref={card}
				role="dialog"
				aria-modal="true"
				aria-labelledby={titleId}
				data-slot="tutorial-tarjeta"
				className={cn(
					"absolute flex flex-col gap-2.5 rounded-[14px] border bg-card p-3.5 text-xs text-card-foreground shadow-xl",
					!mobile && "transition-[left,top] duration-200",
				)}
				style={
					mobile
						? {
								// En móvil: todo el ancho, pegada al lado contrario de la zona y
								// por encima de las zonas seguras.
								left: 16,
								right: 16,
								...(side === "abajo"
									? { bottom: "calc(env(safe-area-inset-bottom) + 16px)" }
									: { top: "calc(env(safe-area-inset-top) + 16px)" }),
							}
						: { width: WIDTH, left: placement.left, top: placement.top }
				}
			>
				<div className="flex items-start gap-2">
					<h2 id={titleId} className="flex-1 text-sm font-semibold">
						{t(step.titulo)}
					</h2>
					<Button
						size="icon-xs"
						variant="ghost"
						onClick={close}
						aria-label={t("Close the tutorial")}
					>
						<Icon icon="lucide:x" />
					</Button>
				</div>
				{mobile ? (
					<ScrollArea viewportClassName="max-h-[36dvh]">
						<p className="leading-relaxed text-muted-foreground">{t(step.texto)}</p>
					</ScrollArea>
				) : (
					<p className="leading-relaxed text-muted-foreground">{t(step.texto)}</p>
				)}
				<div className="flex items-center gap-1.5">
					<span className="flex-1 text-[11px] text-muted-foreground">
						{t("Step {a} of {b}", { a: i + 1, b: steps.length })}
					</span>
					{i > 0 && (
						<Button size="sm" variant="ghost" onClick={() => setI(i - 1)}>
							<Icon icon="lucide:chevron-left" />
							{t("Back##previous")}
						</Button>
					)}
					<Button ref={nextNumber} size="sm" onClick={() => (last ? close() : setI(i + 1))}>
						{last ? t("Finish##end") : t("Next")}
						{!last && <Icon icon="lucide:chevron-right" />}
					</Button>
				</div>
			</div>
		</div>,
		document.body,
	);
}

/**
 * Abre solo el tutorial de cada pantalla la primera vez que se entra en
 * ella, con un momento de espera para que esté pintada y si no hay un
 * diálogo abierto encima.
 */
export function useInitialTutorial() {
	const view = useUi((s) => s.vista);
	useEffect(() => {
		const ui = useUi.getState();
		if (ui.tutorialesVistos.includes(view) || ui.tutorial) return;
		const id = setTimeout(() => {
			const now = useUi.getState();
			if (now.vista !== view || now.tutorial || now.dialogo) return;
			if (document.querySelector('[role="dialog"],[role="alertdialog"]')) return;
			now.abrirTutorial(view);
		}, 700);
		return () => clearTimeout(id);
	}, [view]);
}
