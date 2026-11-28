import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Zone } from "@/bindings/Zone";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useTable } from "@/stores/table-store";
import { destination, moveCards, perform, positions } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { performFor } from "../operations";
import { useScreen } from "../screen";

export type SearchFilter = {
	texto: string;
	tipo: "todo" | "tierra" | "criatura" | "noTierra" | "instantaneo" | "artefacto" | "encantamiento";
	color: "" | "W" | "U" | "B" | "R" | "G" | "C";
};

/** The cards that pass the search filter (name, type and color). */
export function filterCards(cards: CardView[], f: SearchFilter): CardView[] {
	const text = f.texto.trim().toLowerCase();
	return cards.filter((c) => {
		const o = c.origen;
		if (!o) return false;
		const kind = (o.info.tipo ?? "").toLowerCase();
		if (text && !o.nombre.toLowerCase().includes(text) && !kind.includes(text)) return false;
		switch (f.tipo) {
			case "tierra":
				if (!o.info.esTierra) return false;
				break;
			case "noTierra":
				if (o.info.esTierra) return false;
				break;
			case "criatura":
				if (!o.info.esCriatura) return false;
				break;
			case "instantaneo":
				if (!kind.includes("instant") && !kind.includes("sorcery")) return false;
				break;
			case "artefacto":
				if (!kind.includes("artifact")) return false;
				break;
			case "encantamiento":
				if (!kind.includes("enchantment")) return false;
				break;
		}
		if (f.color === "C" && o.info.colores.length > 0) return false;
		if (f.color && f.color !== "C" && !o.info.colores.includes(f.color)) return false;
		return true;
	});
}

/**
 * The cards that have been put on top of the library (in order, the last one on
 * the very top) after moving `id` to `zone`: it is added if it goes on top and
 * removed if it goes elsewhere.
 */
export function topAfterTaking(top: CardId[], id: CardId, zone: Zone): CardId[] {
	const without = top.filter((x) => x !== id);
	return zone === "biblioteca" ? [...without, id] : without;
}

const TYPES: { tipo: SearchFilter["tipo"]; nombre: string }[] = [
	{ tipo: "todo", nombre: markForTranslation("All") },
	{ tipo: "tierra", nombre: markForTranslation("Lands") },
	{ tipo: "noTierra", nombre: markForTranslation("Nonland") },
	{ tipo: "criatura", nombre: markForTranslation("Creatures") },
	{ tipo: "instantaneo", nombre: markForTranslation("Instants and sorceries") },
	{ tipo: "artefacto", nombre: markForTranslation("Artifacts") },
	{ tipo: "encantamiento", nombre: markForTranslation("Enchantments") },
];

const FILTER_COLORS: SearchFilter["color"][] = ["", "W", "U", "B", "R", "G", "C"];

/**
 * A grid of cards with a search box, filters and per-card buttons (to hand, to
 * the battlefield…). For searching the library and for viewing the graveyard,
 * exile, command or sideboard.
 */
function CardGrid({
	cartas: cards,
	filtroInicial: initialFilter,
	acciones: actions,
	separadorAntes: separatorBefore,
}: {
	cartas: CardView[];
	filtroInicial: SearchFilter["tipo"];
	acciones: (c: CardView) => React.ReactNode;
	/** With the "Before" separator: what arrived in previous rounds (graveyard, exile). */
	separadorAntes?: number;
}) {
	const { t } = useLang();
	const [f, setF] = useState<SearchFilter>({ texto: "", tipo: initialFilter, color: "" });
	const visibleItems = useMemo(() => filterCards(cards, f), [cards, f]);
	const now =
		separatorBefore !== undefined
			? visibleItems.filter((c) => c.llegoEnRonda >= separatorBefore)
			: visibleItems;
	const before =
		separatorBefore !== undefined
			? visibleItems.filter((c) => c.llegoEnRonda < separatorBefore)
			: [];
	const renderList = (list: CardView[]) =>
		list.map((c) => (
			<div key={c.id} className="flex w-32 flex-col gap-1">
				<div className="h-[178px] overflow-hidden rounded-carta" {...enlargeHandlers(c.id)}>
					<CardImage imagen={visibleFace(c, true)} ancho={244} nombre={c.origen?.nombre} />
				</div>
				<div className="flex flex-wrap justify-center gap-1">{actions(c)}</div>
			</div>
		));
	return (
		<div className="flex min-h-0 flex-col gap-2.5">
			<div className="flex flex-wrap items-center gap-1.5" data-filtro="">
				<div className="relative">
					<Icon
						icon="lucide:search"
						className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
					/>
					<Input
						autoFocus
						value={f.texto}
						onChange={(e) => setF({ ...f, texto: e.target.value })}
						placeholder={t("Name or type…")}
						className="h-7 w-48 pl-7 text-xs"
					/>
				</div>
				{TYPES.map((x) => (
					<Button
						key={x.tipo}
						size="sm"
						variant={f.tipo === x.tipo ? "default" : "outline"}
						className="h-7 px-2 text-[11px]"
						onClick={() => setF({ ...f, tipo: x.tipo })}
					>
						{t(x.nombre)}
					</Button>
				))}
				{FILTER_COLORS.map((col) => (
					<Button
						key={col || "todos"}
						size="sm"
						variant={f.color === col ? "default" : "outline"}
						className="h-7 w-7 px-0 text-[11px]"
						onClick={() => setF({ ...f, color: col })}
					>
						{col || "∗"}
					</Button>
				))}
			</div>
			<ScrollArea viewportClassName="h-[58vh]">
				<div className="flex flex-wrap gap-2.5 p-1">
					{renderList(now)}
					{before.length > 0 && (
						<>
							<div className="flex w-full items-center gap-2 text-[11px] text-muted-foreground">
								<span className="h-px flex-1 bg-border" />
								{t("Earlier")}
								<span className="h-px flex-1 bg-border" />
							</div>
							{renderList(before)}
						</>
					)}
					{visibleItems.length === 0 && (
						<p className="p-4 text-xs text-muted-foreground">{t("No card matches.")}</p>
					)}
				</div>
			</ScrollArea>
		</div>
	);
}

function CardButton({
	ayuda: help,
	onClick,
	children,
}: {
	ayuda: string;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<WithTooltip content={help}>
			<Button size="icon" variant="outline" className="size-6" onClick={onClick} aria-label={help}>
				{children}
			</Button>
		</WithTooltip>
	);
}

/** Search the library (tutor, search for a land, view the library). On close, offers to shuffle. */
export function SearchDialog({
	de: from,
	filtro: filter,
}: {
	de: PlayerId;
	filtro: "todo" | "tierra";
}) {
	const { t } = useLang();
	const library = useTable((s) => s.zonas[`${from}:biblioteca`]);
	const all = useTable((s) => s.cartas);
	const [takenOut, setTakenOut] = useState(false);
	// What has been put on top while it is open, in the order it was put
	// (the last one ends up on the very top): shuffling does not undo it.
	const [top, setTop] = useState<CardId[]>([]);
	const cards = useMemo(
		() =>
			(library?.visibles ?? [])
				.sort(([a], [b]) => a - b)
				.map(([, id]) => all[id])
				.filter((c): c is CardView => !!c),
		[library, all],
	);
	const takeOut = (id: CardId, zone: Zone, s = positions.arriba) => {
		setTakenOut(true);
		setTop((a) => topAfterTaking(a, id, zone));
		void moveCards([id], destination(zone, s, zone === "campo" ? from : null));
	};
	const close = (shuffle: boolean) => {
		useScreen.getState().abrir(null);
		if (!shuffle) return void perform({ que: "dejarDeMirar", de: from });
		// In a real game you shuffle and then put the card on top:
		// here, the same, even if it was put before shuffling.
		void (async () => {
			// The library that was looked at (someone else's, over the network, is shuffled in their name).
			if (!(await performFor(from, { que: "barajar" })) || top.length === 0) return;
			await moveCards(top, destination("biblioteca", positions.arriba, from));
		})();
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close(false)}>
			<AdaptiveDialog className="sm:max-w-5xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Library")}</DialogTitle>
					<DialogDescription>{t("{n} cards", { n: cards.length })}</DialogDescription>
				</DialogHeader>
				<CardGrid
					cartas={cards}
					filtroInicial={filter === "tierra" ? "tierra" : "todo"}
					acciones={(c) => (
						<>
							<CardButton ayuda={t("Hand")} onClick={() => takeOut(c.id, "mano")}>
								<Icon icon="lucide:hand" className="size-3" />
							</CardButton>
							<CardButton ayuda={t("Battlefield")} onClick={() => takeOut(c.id, "campo")}>
								<Icon icon="lucide:layout-grid" className="size-3" />
							</CardButton>
							<CardButton
								ayuda={t("Top")}
								onClick={() => takeOut(c.id, "biblioteca", positions.arriba)}
							>
								<Icon icon="lucide:arrow-up-to-line" className="size-3" />
							</CardButton>
							<CardButton ayuda={t("Graveyard")} onClick={() => takeOut(c.id, "cementerio")}>
								<Icon icon="game-icons:tombstone" className="size-3" />
							</CardButton>
						</>
					)}
				/>
				{top.length > 0 && (
					<p className="text-xs text-muted-foreground">
						{t("When shuffling, the cards you put on top go back on top.")}
					</p>
				)}
				<DialogFooter>
					<Button variant="outline" onClick={() => close(false)}>
						{t("Close without shuffling")}
					</Button>
					<Button onClick={() => close(true)} variant={takenOut ? "default" : "secondary"}>
						{t("Shuffle and close")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

const ZONE_NAMES: Partial<Record<Zone, string>> = {
	cementerio: markForTranslation("Graveyard"),
	exilio: markForTranslation("Exile"),
	mando: markForTranslation("Command zone"),
	banquillo: markForTranslation("Sideboard"),
};

/** View the graveyard, exile, command or sideboard, with the "Before" separator. */
/**
 * **View a whole zone** without taking the cards out one by one. For graveyard
 * and exile there are tabs to switch between them and, with several players, a
 * selector with each one's (and how many each has): it opens from the bar, the
 * zone menu or with a double click on it.
 */
export function ZoneDialog({ jugador: player, zona: zone }: { jugador: PlayerId; zona: Zone }) {
	const { t } = useLang();
	const [from, setFrom] = useState(player);
	const [which, setWhich] = useState(zone);
	const v = useTable((s) => s.zonas[`${from}:${which}`]);
	const all = useTable((s) => s.cartas);
	const players = useTable((s) => s.jugadores);
	const zones = useTable((s) => s.zonas);
	const round = useTable((s) => s.general?.turno.ronda ?? 0);
	const cards = useMemo(
		() =>
			[...(v?.cartas ?? [])]
				.reverse()
				.map((id) => all[id])
				.filter((c): c is CardView => !!c),
		[v, all],
	);
	const showTabs = zone === "cementerio" || zone === "exilio";
	const counts = (j: PlayerId, z: Zone) => zones[`${j}:${z}`]?.cuantas ?? 0;
	const list = Object.values(players);
	// The battlefield belongs to whoever moves: stealing from someone's graveyard brings it to yours.
	const a = (id: CardId, z: Zone, s = positions.arriba) =>
		void moveCards([id], destination(z, s, null));
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().abrir(null)}>
			<AdaptiveDialog className="sm:max-w-5xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>
						{ZONE_NAMES[which] ? t(ZONE_NAMES[which]) : t("Zone")}
						{list.length > 1 && ` · ${players[from]?.nombre ?? ""}`}
					</DialogTitle>
					<DialogDescription>{t("{n} cards", { n: cards.length })}</DialogDescription>
				</DialogHeader>
				{showTabs && (
					<div className="flex flex-wrap items-center gap-1.5">
						{(["cementerio", "exilio"] as const).map((z) => (
							<Button
								key={z}
								size="sm"
								variant={which === z ? "default" : "outline"}
								onClick={() => setWhich(z)}
							>
								{z === "cementerio" ? (
									<Icon icon="game-icons:tombstone" />
								) : (
									<Icon icon="lucide:trash-2" />
								)}
								{t(ZONE_NAMES[z] ?? "")} · {counts(from, z)}
							</Button>
						))}
						{list.length > 1 && <span className="mx-1 h-5 w-px bg-border" />}
						{list.length > 1 &&
							list.map((j) => (
								<Button
									key={j.id}
									size="sm"
									variant={from === j.id ? "default" : "outline"}
									onClick={() => setFrom(j.id)}
								>
									<span className="size-2.5 rounded-full" style={{ background: j.color }} />
									{j.nombre} · {counts(j.id, which)}
								</Button>
							))}
					</div>
				)}
				<CardGrid
					cartas={cards}
					filtroInicial="todo"
					separadorAntes={which === "cementerio" || which === "exilio" ? round : undefined}
					acciones={(c) => (
						<>
							<CardButton ayuda={t("Hand")} onClick={() => a(c.id, "mano")}>
								<Icon icon="lucide:hand" className="size-3" />
							</CardButton>
							<CardButton ayuda={t("Battlefield")} onClick={() => a(c.id, "campo")}>
								<Icon icon="lucide:layout-grid" className="size-3" />
							</CardButton>
							{which !== "cementerio" && (
								<CardButton ayuda={t("Graveyard")} onClick={() => a(c.id, "cementerio")}>
									<Icon icon="game-icons:tombstone" className="size-3" />
								</CardButton>
							)}
							{which !== "exilio" && (
								<CardButton ayuda={t("Exile")} onClick={() => a(c.id, "exilio")}>
									<Icon icon="lucide:trash-2" className="size-3" />
								</CardButton>
							)}
							<CardButton
								ayuda={t("Bottom")}
								onClick={() => a(c.id, "biblioteca", positions.abajo)}
							>
								<Icon icon="lucide:arrow-down-to-line" className="size-3" />
							</CardButton>
						</>
					)}
				/>
			</AdaptiveDialog>
		</Dialog>
	);
}
