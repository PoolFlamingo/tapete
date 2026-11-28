import { useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, cardsIn, NONE, useTable } from "@/stores/table-store";
import { destination, moveCards, positions, zoneOf } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { CardMenu } from "../menus/card-menu";
import * as op from "../operations";
import { handHiddenByTurn, othersBattlefield } from "../privacy";
import { useScreen } from "../screen";
import { groupHand, type HandGroup, type HandGrouping, MAX_COST } from "./hand-logic";

/** Cómo se agrupó la mano la última vez (se recuerda mientras dure la app). */
let savedGrouping: HandGrouping = "tipo";

/**
 * **La mano entera del móvil** (plan de la mesa, B5.10): todas las cartas a
 * pantalla completa, agrupadas por tipo o por coste. Tocar una la elige y la
 * lee en grande; mantenerla pulsada (o su «⋯») abre su menú de siempre; abajo,
 * lo que más se hace con la elegida (jugarla, descartarla). Es solo otra
 * forma de ver la mano: lo que se hace con ella lo manda a Rust como siempre.
 */
export function FullHand() {
	const isOpen = useScreen((s) => s.capa === "mano");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useScreen.getState().setCapa(null)}>
			{isOpen && <HandContent />}
		</Dialog>
	);
}

function HandContent() {
	const { t } = useLang();
	// Siempre la mano propia, aunque se mire otro tablero (con «Enfocar al
	// jugador activo» la vista salta al rival en su turno). El espectador no
	// tiene mano: la del tablero que mira.
	const me = useTable((s) => s.yo ?? boardOf(s));
	const ids = useTable(useShallow((s) => cardsIn(s, zoneOf(me, "mano"))));
	const cards = useTable((s) => s.cartas);
	const online = useNet((s) => s.papel !== null);
	const shown = useScreen((s) => s.manoMostrada);
	const isPrivate = useTable((s) => handHiddenByTurn(s, me, online, shown));
	const name = useTable((s) => s.jugadores[me]?.nombre ?? "");
	const own = useTable((s) => s.yo === me);
	const chosen = useTable((s) => (s.seleccion.length === 1 ? (s.seleccion[0] ?? null) : null));
	const [by, setBy] = useState<HandGrouping>(savedGrouping);
	const visibleItems = isPrivate ? NONE : ids;
	const groups = useMemo(
		() =>
			groupHand(
				visibleItems.flatMap((id) => (cards[id] ? [cards[id]] : [])),
				by,
			),
		[visibleItems, cards, by],
	);
	const isInHand = chosen !== null && ids.includes(chosen);
	const title = (g: HandGroup) => groupTitle(g, t);
	const chooseGrouping = (p: HandGrouping) => {
		savedGrouping = p;
		setBy(p);
	};

	return (
		<AdaptiveDialog
			className="flex flex-col gap-2.5 sm:max-w-3xl"
			cambiosSinGuardar={false}
			data-tutorial="mesa-mano-completa"
		>
			<DialogTitle className="flex items-center gap-2 pr-10 text-sm">
				<Icon icon="lucide:hand" className="size-4" />
				{ids.length === 1
					? t("Una carta en la mano")
					: t("{n} cartas en la mano", { n: ids.length })}
				<span className="ml-auto flex gap-1" role="tablist">
					{(
						[
							["tipo", t("Por tipo")],
							["coste", t("Por coste")],
						] as const
					).map(([id, text]) => (
						<button
							key={id}
							type="button"
							role="tab"
							aria-selected={by === id}
							onClick={() => chooseGrouping(id)}
							className={cn(
								"min-h-11 rounded-lg border px-3 text-xs font-medium",
								by === id ? "border-primary bg-primary text-primary-foreground" : "bg-muted/40",
							)}
						>
							{text}
						</button>
					))}
				</span>
			</DialogTitle>
			<DialogDescription className="sr-only">
				{t("Toca una carta para elegirla y leerla; mantenla pulsada para ver su menú.")}
			</DialogDescription>
			<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
				<div className="flex flex-col gap-3 p-1">
					{isPrivate && (
						<Button
							variant="outline"
							onClick={() => useScreen.getState().mostrarMano(me)}
							className="self-start"
						>
							<Icon icon="lucide:eye" className="size-4" />
							{t("Mano de {nombre}: pulsa para verla", { nombre: name })}
						</Button>
					)}
					{!isPrivate && ids.length === 0 && (
						<p className="p-6 text-center text-xs text-muted-foreground">
							{own ? t("No tienes cartas en la mano.") : t("No ves la mano de este jugador.")}
						</p>
					)}
					{groups.map((g) => (
						<section key={`${g.por}:${g.clave}`} className="flex flex-col gap-1.5">
							<h3 className="text-xs font-semibold text-muted-foreground">
								{title(g)} · {g.ids.length}
							</h3>
							<div className="flex flex-wrap gap-2.5">
								{g.ids.map((id) => (
									<HandCardTile key={id} id={id} />
								))}
							</div>
						</section>
					))}
				</div>
			</ScrollArea>
			{isInHand && chosen !== null && <SelectedCardActions id={chosen} />}
		</AdaptiveDialog>
	);
}

function groupTitle(g: HandGroup, t: (s: string, v?: Record<string, string | number>) => string) {
	if (g.por === "tipo") {
		switch (g.clave) {
			case "tierra":
				return t("Tierras");
			case "criatura":
				return t("Criaturas");
			case "planeswalker":
				return t("Planeswalkers");
			case "instantaneo":
				return t("Instantáneos");
			case "conjuro":
				return t("Conjuros");
			case "artefacto":
				return t("Artefactos");
			case "encantamiento":
				return t("Encantamientos");
			case "batalla":
				return t("Batallas");
			default:
				return t("Otras");
		}
	}
	if (g.clave === "tierras") return t("Tierras");
	return g.clave >= MAX_COST
		? t("Coste {n} o más", { n: MAX_COST })
		: t("Coste {n}", { n: g.clave });
}

/** Una carta de la mano: un toque la elige y la lee; mantenerla abre su menú. */
function HandCardTile({ id }: { id: CardId }) {
	const c = useTable((s) => s.cartas[id]);
	const chosen = useTable((s) => s.seleccion.length === 1 && s.seleccion[0] === id);
	if (!c) return null;
	return (
		<CardMenu c={c}>
			<div
				data-carta-mano={id}
				{...enlargeHandlers(id)}
				onClick={() => useTable.getState().seleccionar([id])}
				className={cn(
					"relative h-40 w-28 shrink-0 overflow-hidden rounded-carta shadow-lg",
					chosen && "ring-3 ring-primary ring-offset-2 ring-offset-background",
				)}
			>
				<CardImage imagen={visibleFace(c)} ancho={244} nombre={c.origen?.nombre} />
			</div>
		</CardMenu>
	);
}

/** Lo que más se hace con la carta elegida de la mano, a mano. */
function SelectedCardActions({ id }: { id: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cartas[id]);
	const noPermission = useTable((s) => (c ? othersBattlefield(s, c) : true));
	const looking = useNet((s) => s.papel === "espectador");
	if (!c || looking) return null;
	const openMenu = () => {
		const el = document.querySelector<HTMLElement>(`[data-carta-mano="${id}"]`);
		const r = el?.getBoundingClientRect();
		el?.dispatchEvent(
			new MouseEvent("contextmenu", {
				bubbles: true,
				cancelable: true,
				clientX: (r?.left ?? 0) + (r?.width ?? 0) / 2,
				clientY: (r?.top ?? 0) + (r?.height ?? 0) / 2,
			}),
		);
	};
	return (
		<div className="flex shrink-0 items-center justify-between gap-2">
			<span className="min-w-0 flex-1 truncate text-xs font-medium">
				{c.origen?.nombre ?? t("Carta")}
			</span>
			<div className="flex shrink-0 gap-1.5">
				<Button
					disabled={noPermission}
					onClick={() => void moveCards([id], destination("campo", positions.arriba, c.dueno))}
				>
					<Icon icon="lucide:play" className="size-4" />
					{t("Jugar")}
				</Button>
				<Button
					variant="outline"
					disabled={noPermission}
					onClick={() => void op.moveToZone(id, "cementerio")}
				>
					<Icon icon="game-icons:tombstone" className="size-4" />
					{t("Al cementerio")}
				</Button>
				<Button variant="outline" size="icon" aria-label={t("Menú de la carta")} onClick={openMenu}>
					<Icon icon="lucide:ellipsis" className="size-4" />
				</Button>
			</div>
		</div>
	);
}
