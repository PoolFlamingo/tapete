import { useEffect, useRef, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { Decision } from "@/bindings/Decision";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useTable, zoneKey } from "@/stores/table-store";
import { perform } from "../actions";
import { useMobileTable } from "../table-format";
import { GhostCardView } from "./ghost-card";
import { useGhostCardHover } from "./ghost-preview";
import { baseLine, title, why } from "./texts";

const NONE: CardId[] = [];

function ShortcutHint({ children }: { children: React.ReactNode }) {
	return (
		<kbd className="rounded border border-current/40 px-1 font-mono text-[10px] opacity-80">
			{children}
		</kbd>
	);
}

/** La carta del aviso: al pasar el ratón por ella (o al tocarla) sale en grande (`VistaFantasma`). */
function PointableCard({
	nombre: name,
	pequena: small = false,
}: {
	nombre: string;
	pequena?: boolean;
}) {
	const hover = useGhostCardHover(name);
	return (
		<div className="shrink-0 cursor-zoom-in" {...hover}>
			<GhostCardView nombre={name} ancho={small ? 244 : 488} className={small ? "w-14" : "w-36"} />
		</div>
	);
}

/**
 * **La reacción del fantasma** (`capturas/playgroup/90-spar-prompt-4.jpg`):
 * qué hace y con qué carta, «¿Por qué ahora?», «Ver el porqué» y las tres
 * respuestas (Intro, A, Esc). Mientras espera respuesta, los atajos de la
 * mesa no van (es un `role="dialog"`). En un sacrificio, «Resolverla» pide
 * antes qué criatura se sacrifica.
 */
export function PendingReaction() {
	const { t } = useLang();
	const pending = useTable(
		(s) => s.general?.sparring.reacciones.find((r) => r.decision === null) ?? null,
	);
	const me = useTable((s) => s.yo ?? 0);
	const battlefield = useTable(
		(s) => s.zonas[zoneKey({ tipo: "de", jugador: me, zona: "campo" })]?.cartas ?? NONE,
	);
	const cards = useTable((s) => s.cartas);
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	const [showBase, setShowBase] = useState(false);
	const [choosing, setChoosing] = useState(false);
	const id = pending?.reaccion.id ?? null;
	useEffect(() => {
		if (id !== null) {
			setShowBase(false);
			setChoosing(false);
		}
	}, [id]);

	const decide = (decision: Decision, choice: CardId | null = null) => {
		if (id === null) return;
		void perform({ que: "decidirSparring", reaccion: id, decision, eleccion: choice });
	};
	const resolve = () => {
		if (pending?.reaccion.tipo === "sacrificio") setChoosing(true);
		else decide("aceptar");
	};
	const keys = useRef({ resolver: resolve, decidir: decide, eligiendo: choosing });
	keys.current = { resolver: resolve, decidir: decide, eligiendo: choosing };

	useEffect(() => {
		if (id === null) return;
		const handleKey = (e: KeyboardEvent) => {
			const el = e.target as HTMLElement | null;
			if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)) {
				return;
			}
			// Otro diálogo encima (el de «Cómo funciona»): ese manda.
			if (document.querySelectorAll('[role="dialog"]').length > 1) return;
			const k = keys.current;
			const keyName = e.key.toLowerCase();
			if (keyName === "enter" && !k.eligiendo) k.resolver();
			else if (keyName === "a" && !k.eligiendo) k.decidir("teniaRespuesta");
			else if (keyName === "escape") {
				if (k.eligiendo) setChoosing(false);
				else k.decidir("noAplica");
			} else return;
			e.preventDefault();
			e.stopImmediatePropagation();
		};
		window.addEventListener("keydown", handleKey, true);
		return () => window.removeEventListener("keydown", handleKey, true);
	}, [id]);

	if (!pending) return null;
	const r = pending.reaccion;
	const target =
		r.objetivo[0] !== undefined ? (cards[r.objetivo[0]]?.origen?.nombre ?? t("una carta")) : "";
	const creatures = battlefield.filter((c) => {
		const v = cards[c];
		return v && (v.bocaAbajo || v.origen?.info.esCriatura);
	});

	const choice = (
		<div className="flex flex-col gap-1.5">
			<p className="font-medium">{t("Elige la criatura que sacrificas")}</p>
			<ScrollArea viewportClassName={mobile ? "max-h-28" : "max-h-40"}>
				<div className="flex flex-col gap-1 p-1">
					{creatures.map((c) => (
						<Button
							key={c}
							size="sm"
							variant="outline"
							className="justify-start"
							onClick={() => decide("aceptar", c)}
						>
							{cards[c]?.origen?.nombre ?? t("una carta")}
						</Button>
					))}
				</div>
			</ScrollArea>
			<Button size="sm" variant="ghost" onClick={() => setChoosing(false)}>
				{t("Cancelar")} {!mobile && <ShortcutHint>Esc</ShortcutHint>}
			</Button>
		</div>
	);

	if (mobile) {
		// En el móvil, compacto: la carta en pequeño (al tocarla sale en grande), el porqué
		// plegado y las tres respuestas en una fila. De lado va arriba, entre la barra de
		// jugadores (7,5 rem) y la vida del fantasma (13,5 rem); de pie, a lo ancho bajo esa vida.
		return (
			<div
				role="dialog"
				aria-modal="false"
				aria-label={t("Rival fantasma")}
				className={cn(
					"absolute z-[8500] flex flex-col gap-1.5 rounded-xl border border-primary/50 bg-card/95 p-2 text-xs shadow-2xl backdrop-blur-md animate-in fade-in",
					horizontal
						? "top-12 right-[13.5rem] left-[7.5rem] mx-auto max-w-[30rem]"
						: "inset-x-2 top-[6.5rem]",
				)}
			>
				<div className="flex items-start gap-2">
					<PointableCard nombre={r.carta.nombre} pequena />
					<div className="flex min-w-0 flex-1 flex-col gap-0.5">
						<div className="flex items-center gap-1 text-[10px] font-semibold tracking-wide text-primary uppercase">
							<Icon icon="game-icons:ghost" className="size-3.5" />
							{t("Rival fantasma")}
						</div>
						<h3 className="line-clamp-2 font-semibold">{title(r, target, t)}</h3>
						<p className="truncate text-muted-foreground">
							{r.carta.nombre}
							{r.carta.coste && <span className="ml-1 font-mono text-[10px]">{r.carta.coste}</span>}
						</p>
						<button
							type="button"
							onClick={() => setShowBase((v) => !v)}
							className="self-start py-1 text-[10px] font-semibold text-primary uppercase"
						>
							{showBase ? t("Ocultar el porqué") : t("¿Por qué ahora?")}
						</button>
					</div>
				</div>
				{showBase && (
					<ScrollArea viewportClassName="max-h-24">
						<div className="flex flex-col gap-1 p-0.5">
							<p className="text-foreground/90">{why(r.porQue, t)}</p>
							<ul className="flex list-disc flex-col gap-0.5 pl-4 text-muted-foreground">
								{r.base.map((b) => (
									<li key={b.clave}>{baseLine(b, t)}</li>
								))}
							</ul>
						</div>
					</ScrollArea>
				)}
				{choosing ? (
					choice
				) : (
					<div className="flex gap-1.5">
						<Button
							size="sm"
							className="h-auto min-w-0 flex-1 px-1.5 py-1 leading-tight whitespace-normal"
							onClick={resolve}
						>
							{t("Resolverla")}
						</Button>
						<Button
							size="sm"
							variant="outline"
							className="h-auto min-w-0 flex-1 px-1.5 py-1 leading-tight whitespace-normal"
							onClick={() => decide("teniaRespuesta")}
						>
							{t("Tengo respuesta")}
						</Button>
						<Button
							size="sm"
							variant="ghost"
							className="h-auto min-w-0 flex-1 px-1.5 py-1 leading-tight whitespace-normal"
							onClick={() => decide("noAplica")}
						>
							{t("No aplica")}
						</Button>
					</div>
				)}
			</div>
		);
	}

	return (
		<div
			role="dialog"
			aria-modal="false"
			aria-label={t("Rival fantasma")}
			className="absolute top-16 left-1/2 z-[8500] flex w-[22rem] -translate-x-1/2 flex-col gap-2.5 rounded-xl border border-primary/50 bg-card/95 p-3 text-xs shadow-2xl backdrop-blur-md animate-in fade-in zoom-in-95"
		>
			<div className="flex items-center gap-1.5 text-[10px] font-semibold tracking-wide text-primary uppercase">
				<Icon icon="game-icons:ghost" className="size-3.5" />
				{t("Rival fantasma")}
			</div>
			<h3 className="text-sm font-semibold">{title(r, target, t)}</h3>
			<div className="flex items-start gap-2.5">
				<PointableCard nombre={r.carta.nombre} />
				<div className="flex min-w-0 flex-col gap-1.5">
					<p className="font-medium">
						{r.carta.nombre}{" "}
						{r.carta.coste && (
							<span className="rounded border px-1 font-mono text-[10px] text-muted-foreground">
								{r.carta.coste}
							</span>
						)}
					</p>
					<h4 className="text-[10px] font-semibold text-primary uppercase">
						{t("¿Por qué ahora?")}
					</h4>
					<p className="text-foreground/90">{why(r.porQue, t)}</p>
					<button
						type="button"
						onClick={() => setShowBase((v) => !v)}
						className="self-start text-[10px] font-semibold text-primary uppercase underline-offset-2 hover:underline"
					>
						{showBase ? t("Ocultar el porqué") : t("Ver el porqué")}
					</button>
				</div>
			</div>
			{showBase && (
				<ul className="flex list-disc flex-col gap-0.5 rounded-md border bg-muted/40 py-1.5 pr-2 pl-5 text-muted-foreground">
					{r.base.map((b) => (
						<li key={b.clave}>{baseLine(b, t)}</li>
					))}
				</ul>
			)}
			{choosing ? (
				choice
			) : (
				<div className="flex flex-col gap-1.5">
					<Button size="sm" onClick={resolve}>
						{t("Resolverla")} <ShortcutHint>{t("Intro")}</ShortcutHint>
					</Button>
					<Button size="sm" variant="outline" onClick={() => decide("teniaRespuesta")}>
						{t("Tengo respuesta")} <ShortcutHint>A</ShortcutHint>
					</Button>
					<Button size="sm" variant="ghost" onClick={() => decide("noAplica")}>
						{t("No aplica")} <ShortcutHint>Esc</ShortcutHint>
					</Button>
				</div>
			)}
		</div>
	);
}
