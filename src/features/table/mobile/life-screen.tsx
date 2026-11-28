import { useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Dialog, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { boardOf, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "../actions";
import { commandersOf } from "../commander-damage";
import { PlayerMarks } from "../player-marks";
import { useScreen } from "../screen";
import {
	type Accumulator,
	actionFor,
	countedTarget,
	countedTargets,
	createAccumulator,
	createHoldRepeater,
	ghostName,
	type HoldRepeater,
	keyFor,
	type LifeTarget,
	LONG_STEP,
	lifeOf,
	type StatKind,
	sameTarget,
	TAP_STEP,
	toggleTarget,
} from "./life-logic";

type LifeTab = "vida" | "veneno" | "comandante";

/**
 * **La pantalla de vida del móvil** (plan de la mesa, B5.10 e inventario §22):
 * vida, veneno y daño de comandante a pantalla completa. − y + suman de uno en
 * uno con un toque y de diez en diez manteniendo; se pueden elegir varios
 * jugadores a la vez (y el fantasma del solitario) y el cambio va a todos.
 * Manda las mismas `Accion` que los marcadores del tablero
 * (`cuentas-vida.ts`); quién queda fuera lo sigue decidiendo el motor y lo
 * confirma la persona.
 */
export function LifeScreen() {
	const isOpen = useScreen((s) => s.capa === "vida");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useScreen.getState().setCapa(null)}>
			{isOpen && <LifeContent />}
		</Dialog>
	);
}

function LifeContent() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const ghost = useTable((s) => s.general?.fantasma ?? null);
	const others = useTable((s) => s.general?.fantasmasExtra ?? NONE);
	const showGhost = useUi((s) => s.mesa.fantasma);
	const teams = useTable((s) => s.general?.equipos);
	const cards = useTable((s) => s.cartas);
	const viewing = useTable(boardOf);
	const commanders = useMemo(() => commandersOf(cards), [cards]);
	const hasGhost = ghost?.visible === true && showGhost;
	const [selected, setSelected] = useState<LifeTarget[]>([{ tipo: "jugador", id: viewing }]);
	const [tab, setTab] = useState<LifeTab>("vida");
	const [commander, setCommander] = useState<number | null>(null);
	const [, repaint] = useState(0);
	const tallyRef = useRef<StatKind>({ que: "vida" });
	const targets = useRef(new Map<string, { o: LifeTarget; c: StatKind }>());
	const currentCommander = commander ?? commanders[0]?.id ?? null;
	const tally: StatKind =
		tab === "comandante" && currentCommander !== null
			? { que: "comandante", comandante: currentCommander }
			: { que: tab === "veneno" ? "veneno" : "vida" };
	tallyRef.current = tally;

	// Lo que ya tiene un objetivo en una cuenta (para el daño de comandante, que no baja de 0).
	const valueFor = (o: LifeTarget, c: StatKind): number => {
		if (o.tipo === "fantasma" || o.tipo === "otroFantasma") {
			const f = o.tipo === "fantasma" ? ghost : others[o.i];
			if (!f) return 0;
			if (c.que === "vida") return f.vida;
			if (c.que === "veneno") return f.veneno ?? 0;
			return f.danoComandante[c.comandante] ?? 0;
		}
		const j = players[o.id];
		if (!j) return 0;
		if (c.que === "vida") return lifeOf(j, teams);
		if (c.que === "veneno") return j.veneno;
		return j.danoComandante[c.comandante] ?? 0;
	};
	const valueRef = useRef(valueFor);
	valueRef.current = valueFor;

	const accumulator = useRef<Accumulator | null>(null);
	if (accumulator.current === null) {
		accumulator.current = createAccumulator(
			(key, n) => {
				const x = targets.current.get(key);
				if (!x) return;
				const action = actionFor(x.o, x.c, n, valueRef.current(x.o, x.c));
				if (action) void perform(action);
			},
			() => repaint((v) => v + 1),
		);
	}
	// Al cerrar, lo que se haya tocado y no se haya mandado se manda.
	useEffect(() => () => accumulator.current?.vaciar(), []);

	const apply = (delta: number) => {
		// Con vida compartida, un equipo es un solo objetivo aunque se elija a los dos.
		const c = tallyRef.current;
		for (const o of countedTargets(selected, c, players, teams)) {
			const key = keyFor(o, c);
			targets.current.set(key, { o, c });
			accumulator.current?.sumar(key, delta);
		}
	};
	const pendingFor = (o: LifeTarget) =>
		accumulator.current?.pendiente(keyFor(countedTarget(o, tally, players, teams), tally)) ?? 0;

	const solo = selected.length === 1 ? selected[0] : undefined;
	const nameOf = (o: LifeTarget) =>
		o.tipo === "fantasma"
			? ghostName(t, null, others.length)
			: o.tipo === "otroFantasma"
				? ghostName(t, o.i, others.length)
				: (players[o.id]?.nombre ?? "");
	const title =
		tab === "vida" ? t("Vida") : tab === "veneno" ? t("Veneno") : t("Daño de comandante");

	return (
		<AdaptiveDialog
			className="flex flex-col gap-2.5 sm:max-w-3xl"
			cambiosSinGuardar={false}
			data-tutorial="mesa-pantalla-vida"
		>
			<DialogTitle className="sr-only">{title}</DialogTitle>
			<DialogDescription className="sr-only">
				{t("Toca para sumar o restar de uno en uno; mantén pulsado para hacerlo de diez en diez.")}
			</DialogDescription>
			<div className="flex shrink-0 items-center gap-1.5 pr-10" role="tablist">
				{(
					[
						["vida", t("Vida")],
						["veneno", t("Veneno")],
						["comandante", t("Comandante")],
					] as const
				).map(([id, text]) => (
					<button
						key={id}
						type="button"
						role="tab"
						aria-selected={tab === id}
						disabled={id === "comandante" && commanders.length === 0}
						onClick={() => setTab(id)}
						className={cn(
							"min-h-11 flex-1 rounded-lg border px-2 text-sm font-medium disabled:opacity-40",
							tab === id ? "border-primary bg-primary text-primary-foreground" : "bg-muted/40",
						)}
					>
						{text}
					</button>
				))}
			</div>
			{tab === "comandante" && commanders.length > 0 && (
				<ScrollArea className="shrink-0" viewportClassName="max-w-full">
					<div className="flex gap-1.5 p-1">
						{commanders.map((c) => (
							<button
								key={c.id}
								type="button"
								aria-pressed={currentCommander === c.id}
								onClick={() => setCommander(c.id)}
								className={cn(
									"flex min-h-11 shrink-0 items-center gap-1.5 rounded-lg border px-2.5 text-xs",
									currentCommander === c.id ? "border-primary bg-primary/15" : "bg-muted/40",
								)}
							>
								<Icon icon="game-icons:crown" className="size-4" />
								{c.nombre}
							</button>
						))}
					</div>
				</ScrollArea>
			)}
			<div className="flex min-h-0 flex-1 gap-2.5">
				<ScrollArea className="w-52 shrink-0" viewportClassName="h-full">
					<div className="flex flex-col gap-1 p-1">
						<p className="px-1 text-[11px] text-muted-foreground">
							{t("Elige a quién; puedes elegir a varios.")}
						</p>
						{seats.map((id) => {
							const j = players[id];
							if (!j) return null;
							const o: LifeTarget = { tipo: "jugador", id };
							const sel = selected.some((x) => sameTarget(x, o));
							const p = pendingFor(o);
							return (
								<button
									key={id}
									type="button"
									aria-pressed={sel}
									onClick={() => setSelected((e) => toggleTarget(e, o))}
									className={cn(
										"flex min-h-11 items-center gap-2 rounded-lg border px-2 py-1 text-left text-xs",
										sel ? "border-primary bg-primary/15" : "bg-muted/40",
										j.eliminado && "opacity-50",
									)}
								>
									<span className="size-3 shrink-0 rounded-full" style={{ background: j.color }} />
									<span className="flex min-w-0 flex-1 flex-col leading-tight">
										<span className="truncate font-medium">{j.nombre}</span>
										<PlayerMarks jugador={id} pequeno />
									</span>
									<StatValue valor={valueFor(o, tally)} pendiente={p} />
								</button>
							);
						})}
						{hasGhost &&
							[null, ...others.map((_, i) => i)].map((other) => {
								const o: LifeTarget =
									other === null ? { tipo: "fantasma" } : { tipo: "otroFantasma", i: other };
								const chosen = selected.some((x) => sameTarget(x, o));
								return (
									<button
										key={other ?? "primero"}
										type="button"
										aria-pressed={chosen}
										onClick={() => setSelected((e) => toggleTarget(e, o))}
										className={cn(
											"flex min-h-11 items-center gap-2 rounded-lg border px-2 py-1 text-left text-xs",
											chosen ? "border-primary bg-primary/15" : "bg-muted/40",
										)}
									>
										<Icon icon="game-icons:ghost" className="size-4 shrink-0 opacity-80" />
										<span className="min-w-0 flex-1 truncate font-medium">{nameOf(o)}</span>
										<StatValue valor={valueFor(o, tally)} pendiente={pendingFor(o)} />
									</button>
								);
							})}
					</div>
				</ScrollArea>
				<div className="flex min-w-0 flex-1 items-center justify-center gap-4">
					<AddButton signo={-1} alSumar={apply} />
					<div className="flex min-w-24 flex-col items-center text-center leading-tight">
						{solo ? (
							<>
								<span className="max-w-40 truncate text-xs text-muted-foreground">
									{nameOf(solo)}
								</span>
								<span className="text-6xl font-bold tabular-nums">
									{valueFor(solo, tally) + pendingFor(solo)}
								</span>
								{pendingFor(solo) !== 0 && (
									<span className="text-xs text-muted-foreground tabular-nums">
										{valueFor(solo, tally)} {pendingFor(solo) > 0 ? "+" : "−"}{" "}
										{Math.abs(pendingFor(solo))}
									</span>
								)}
							</>
						) : (
							<>
								<span className="text-xs text-muted-foreground">
									{t("{n} jugadores elegidos", { n: selected.length })}
								</span>
								<Icon icon="lucide:users" className="size-10 text-muted-foreground" />
							</>
						)}
					</div>
					<AddButton signo={1} alSumar={apply} />
				</div>
			</div>
		</AdaptiveDialog>
	);
}

/** El número de un jugador en la lista, con lo que va sin mandar. */
function StatValue({ valor: value, pendiente: pending }: { valor: number; pendiente: number }) {
	return (
		<span className="flex flex-col items-end leading-none tabular-nums">
			<b className="text-base">{value + pending}</b>
			{pending !== 0 && (
				<span className="text-[10px] text-muted-foreground">
					{pending > 0 ? "+" : "−"}
					{Math.abs(pending)}
				</span>
			)}
		</span>
	);
}

/**
 * Un botón de − o +: un toque suma 1, mantenido suma 10 y repite mientras siga
 * pulsado. El clic que llega al soltar no hace nada más (todo va por los
 * eventos del puntero, que no se pierden aunque el dedo se salga del botón).
 */
function AddButton({
	signo: sign,
	alSumar: onAdd,
}: {
	signo: 1 | -1;
	alSumar: (delta: number) => void;
}) {
	const { t } = useLang();
	const last = useRef(onAdd);
	last.current = onAdd;
	const holder = useRef<HoldRepeater | null>(null);
	if (holder.current === null) {
		holder.current = createHoldRepeater(() => last.current(sign * LONG_STEP));
	}
	useEffect(() => () => holder.current?.cancelar(), []);
	return (
		<button
			type="button"
			aria-label={sign > 0 ? t("Sumar") : t("Restar")}
			onPointerDown={(e) => {
				e.currentTarget.setPointerCapture(e.pointerId);
				holder.current?.bajar();
			}}
			onPointerUp={() => {
				if (holder.current?.subir()) last.current(sign * TAP_STEP);
			}}
			onPointerCancel={() => holder.current?.cancelar()}
			// táctil: mantener el dedo no abre el menú del sistema (sumar de diez en diez va por el puntero).
			onContextMenu={(e) => e.preventDefault()}
			className="flex size-24 shrink-0 touch-none items-center justify-center rounded-full border-2 bg-muted/40 text-5xl leading-none font-light select-none active:bg-primary/20"
		>
			{sign > 0 ? "+" : "−"}
		</button>
	);
}
