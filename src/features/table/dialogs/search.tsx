import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Zone } from "@/bindings/Zone";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ContextMenu, ContextMenuItem, ContextMenuTrigger } from "@/components/ui/context-menu";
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
import { useFormFactor } from "@/lib/form-factor";
import { useTable } from "@/stores/table-store";
import { destination, moveCards, perform, positions, sharedDestination } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { fitsInCommand, performFor } from "../operations";
import { useScreen } from "../screen";

export type SearchFilter = {
	text: string;
	kind: "all" | "land" | "creature" | "nonland" | "instant" | "artifact" | "enchantment";
	color: "" | "W" | "U" | "B" | "R" | "G" | "C";
};

/** The cards that pass the search filter (name, type and color). */
export function filterCards(cards: CardView[], f: SearchFilter): CardView[] {
	const text = f.text.trim().toLowerCase();
	return cards.filter((c) => {
		const o = c.origin;
		if (!o) return false;
		const kind = (o.info.kind ?? "").toLowerCase();
		if (text && !o.name.toLowerCase().includes(text) && !kind.includes(text)) return false;
		switch (f.kind) {
			case "land":
				if (!o.info.isLand) return false;
				break;
			case "nonland":
				if (o.info.isLand) return false;
				break;
			case "creature":
				if (!o.info.isCreature) return false;
				break;
			case "instant":
				if (!kind.includes("instant") && !kind.includes("sorcery")) return false;
				break;
			case "artifact":
				if (!kind.includes("artifact")) return false;
				break;
			case "enchantment":
				if (!kind.includes("enchantment")) return false;
				break;
		}
		if (f.color === "C" && o.info.colors.length > 0) return false;
		if (f.color && f.color !== "C" && !o.info.colors.includes(f.color)) return false;
		return true;
	});
}

/** Where a card of the grid can be sent, with its button or from its menu. */
type Target =
	| "hand"
	| "battlefield"
	| "stack"
	| "top"
	| "bottom"
	| "graveyard"
	| "exile"
	| "exileFaceDown"
	| "command";

/** Each target: its icon, its name on the button and in the menu. In the order of the menu. */
const TARGETS: { target: Target; icon: string; name: string; inMenu: string }[] = [
	{
		target: "hand",
		icon: "lucide:hand",
		name: markForTranslation("Hand"),
		inMenu: markForTranslation("To hand"),
	},
	{
		target: "battlefield",
		icon: "lucide:layout-grid",
		name: markForTranslation("Battlefield"),
		inMenu: markForTranslation("To battlefield"),
	},
	{
		target: "stack",
		icon: "lucide:sparkles",
		name: markForTranslation("Cast (to the stack)"),
		inMenu: markForTranslation("Cast (to the stack)"),
	},
	{
		target: "top",
		icon: "lucide:arrow-up-to-line",
		name: markForTranslation("Top"),
		inMenu: markForTranslation("Top of library"),
	},
	{
		target: "bottom",
		icon: "lucide:arrow-down-to-line",
		name: markForTranslation("Bottom"),
		inMenu: markForTranslation("Bottom of library"),
	},
	{
		target: "graveyard",
		icon: "game-icons:tombstone",
		name: markForTranslation("Graveyard"),
		inMenu: markForTranslation("To graveyard"),
	},
	{
		target: "exile",
		icon: "lucide:trash-2",
		name: markForTranslation("Exile"),
		inMenu: markForTranslation("To exile"),
	},
	{
		target: "exileFaceDown",
		icon: "lucide:eye-off",
		name: markForTranslation("To exile face down"),
		inMenu: markForTranslation("To exile face down"),
	},
	{
		target: "command",
		icon: "game-icons:crown",
		name: markForTranslation("Command zone"),
		inMenu: markForTranslation("To command zone"),
	},
];

/** Sends a card there. `battlefieldOf`: whose battlefield (`null`: the mover's). */
function send(id: CardId, target: Target, battlefieldOf: PlayerId | null) {
	switch (target) {
		case "stack":
			return void moveCards([id], sharedDestination("stack"));
		case "exileFaceDown":
			return void moveCards([id], destination("exile")).then((ok) => {
				if (ok) void perform({ type: "faceDown", cards: [id], value: true });
			});
		case "top":
		case "bottom":
			return void moveCards([id], destination("library", positions[target]));
		default:
			return void moveCards(
				[id],
				destination(target, positions.top, target === "battlefield" ? battlefieldOf : null),
			);
	}
}

/**
 * The cards that have been put on top of the library (in order, the last one on
 * the very top) after sending `id` to `target`: it is added if it goes on top and
 * removed if it goes elsewhere (also to the bottom).
 */
export function topAfterTaking(top: CardId[], id: CardId, target: Target): CardId[] {
	const without = top.filter((x) => x !== id);
	return target === "top" ? [...without, id] : without;
}

const TYPES: { kind: SearchFilter["kind"]; name: string }[] = [
	{ kind: "all", name: markForTranslation("All") },
	{ kind: "land", name: markForTranslation("Lands") },
	{ kind: "nonland", name: markForTranslation("Nonland") },
	{ kind: "creature", name: markForTranslation("Creatures") },
	{ kind: "instant", name: markForTranslation("Instants and sorceries") },
	{ kind: "artifact", name: markForTranslation("Artifacts") },
	{ kind: "enchantment", name: markForTranslation("Enchantments") },
];

const FILTER_COLORS: SearchFilter["color"][] = ["", "W", "U", "B", "R", "G", "C"];

/**
 * A grid of cards with a search box, filters and per-card buttons (to hand, to
 * the battlefield…); right click (or holding it) has every destination. For searching the library and for viewing the graveyard,
 * exile, command or sideboard.
 */
function CardGrid({
	cards,
	initialFilter,
	buttons,
	notInMenu,
	onSend,
	separatorBefore,
}: {
	cards: CardView[];
	initialFilter: SearchFilter["kind"];
	/** The most used targets, one click away under each card. */
	buttons: Target[];
	/** What the menu leaves out: the zone they are already in. */
	notInMenu?: Zone;
	onSend: (id: CardId, target: Target) => void;
	/** With the "Before" separator: what arrived in previous rounds (graveyard, exile). */
	separatorBefore?: number;
}) {
	const { t } = useLang();
	const { touch } = useFormFactor();
	const [f, setF] = useState<SearchFilter>({ text: "", kind: initialFilter, color: "" });
	const visibleItems = useMemo(() => filterCards(cards, f), [cards, f]);
	const now =
		separatorBefore !== undefined
			? visibleItems.filter((c) => c.enteredRound >= separatorBefore)
			: visibleItems;
	const before =
		separatorBefore !== undefined
			? visibleItems.filter((c) => c.enteredRound < separatorBefore)
			: [];
	const renderList = (list: CardView[]) =>
		list.map((c) => (
			// Five buttons fit in a row (with a finger they are larger and take two).
			<div key={c.id} className="flex w-36 flex-col gap-1">
				<ContextMenu>
					<ContextMenuTrigger asChild>
						<div
							className="aspect-[63/88] w-full overflow-hidden rounded-card"
							{...enlargeHandlers(c.id)}
						>
							<CardImage image={visibleFace(c, true)} width={244} name={c.origin?.name} />
						</div>
					</ContextMenuTrigger>
					<ContextualContent className="w-56 text-xs">
						{TARGETS.filter(
							(x) => x.target !== notInMenu && (x.target !== "command" || fitsInCommand(c.id)),
						).map((x) => (
							<ContextMenuItem key={x.target} onSelect={() => onSend(c.id, x.target)}>
								<Icon icon={x.icon} />
								{t(x.inMenu)}
							</ContextMenuItem>
						))}
					</ContextualContent>
				</ContextMenu>
				<div className="flex flex-wrap justify-center gap-1">
					{TARGETS.filter((x) => buttons.includes(x.target)).map((x) => (
						<WithTooltip key={x.target} content={t(x.name)}>
							<Button
								size="icon"
								variant="outline"
								className="size-6"
								onClick={() => onSend(c.id, x.target)}
								aria-label={t(x.name)}
							>
								<Icon icon={x.icon} className="size-3" />
							</Button>
						</WithTooltip>
					))}
				</div>
			</div>
		));
	return (
		<div className="flex min-h-0 flex-col gap-2.5">
			<div className="flex flex-wrap items-center gap-1.5" data-filter="">
				<div className="relative">
					<Icon
						icon="lucide:search"
						className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
					/>
					<Input
						// With a finger, the cards first: the keyboard would cover them.
						autoFocus={!touch}
						value={f.text}
						onChange={(e) => setF({ ...f, text: e.target.value })}
						placeholder={t("Name or type…")}
						className="h-7 w-48 pl-7 text-xs"
					/>
				</div>
				{TYPES.map((x) => (
					<Button
						key={x.kind}
						size="sm"
						variant={f.kind === x.kind ? "default" : "outline"}
						className="h-7 px-2 text-[11px]"
						onClick={() => setF({ ...f, kind: x.kind })}
					>
						{t(x.name)}
					</Button>
				))}
				{FILTER_COLORS.map((col) => (
					<Button
						key={col || "all"}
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

/** Search the library (tutor, search for a land, view the library). On close, offers to shuffle. */
export function SearchDialog({ from, filter }: { from: PlayerId; filter: "all" | "land" }) {
	const { t } = useLang();
	const library = useTable((s) => s.zones[`${from}:library`]);
	const all = useTable((s) => s.cards);
	const [takenOut, setTakenOut] = useState(false);
	// What has been put on top while it is open, in the order it was put
	// (the last one ends up on the very top): shuffling does not undo it.
	const [top, setTop] = useState<CardId[]>([]);
	const cards = useMemo(
		() =>
			(library?.visible ?? [])
				.sort(([a], [b]) => a - b)
				.map(([, id]) => all[id])
				.filter((c): c is CardView => !!c),
		[library, all],
	);
	const takeOut = (id: CardId, target: Target) => {
		setTakenOut(true);
		setTop((a) => topAfterTaking(a, id, target));
		send(id, target, from);
	};
	const close = (shuffle: boolean) => {
		useScreen.getState().open(null);
		if (!shuffle) return void perform({ type: "stopLooking", from: from });
		// In a real game you shuffle and then put the card on top:
		// here, the same, even if it was put before shuffling.
		void (async () => {
			// The library that was looked at (someone else's, over the network, is shuffled in their name).
			if (!(await performFor(from, { type: "shuffle" })) || top.length === 0) return;
			await moveCards(top, destination("library", positions.top, from));
		})();
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close(false)}>
			<AdaptiveDialog className="sm:max-w-5xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Library")}</DialogTitle>
					<DialogDescription>{t("{n} cards", { n: cards.length })}</DialogDescription>
				</DialogHeader>
				<CardGrid
					cards={cards}
					initialFilter={filter === "land" ? "land" : "all"}
					buttons={["hand", "battlefield", "top", "graveyard", "exile"]}
					onSend={takeOut}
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
	graveyard: markForTranslation("Graveyard"),
	exile: markForTranslation("Exile"),
	command: markForTranslation("Command zone"),
	sideboard: markForTranslation("Sideboard"),
};

const ZONE_BUTTONS: Target[] = ["hand", "battlefield", "bottom", "graveyard", "exile"];

/**
 * **View a whole zone** without taking the cards out one by one. For graveyard
 * and exile there are tabs to switch between them and, with several players, a
 * selector with each one's (and how many each has): it opens from the bar, the
 * zone menu or with a double click on it.
 */
export function ZoneDialog({ player, zone }: { player: PlayerId; zone: Zone }) {
	const { t } = useLang();
	const [from, setFrom] = useState(player);
	const [which, setWhich] = useState(zone);
	const v = useTable((s) => s.zones[`${from}:${which}`]);
	const all = useTable((s) => s.cards);
	const players = useTable((s) => s.players);
	const zones = useTable((s) => s.zones);
	const round = useTable((s) => s.general?.turn.round ?? 0);
	const cards = useMemo(
		() =>
			[...(v?.cards ?? [])]
				.reverse()
				.map((id) => all[id])
				.filter((c): c is CardView => !!c),
		[v, all],
	);
	const showTabs = zone === "graveyard" || zone === "exile";
	const counts = (j: PlayerId, z: Zone) => zones[`${j}:${z}`]?.count ?? 0;
	const list = Object.values(players);
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().open(null)}>
			<AdaptiveDialog className="sm:max-w-5xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>
						{ZONE_NAMES[which] ? t(ZONE_NAMES[which]) : t("Zone")}
						{list.length > 1 && ` · ${players[from]?.name ?? ""}`}
					</DialogTitle>
					<DialogDescription>{t("{n} cards", { n: cards.length })}</DialogDescription>
				</DialogHeader>
				{showTabs && (
					<div className="flex flex-wrap items-center gap-1.5">
						{(["graveyard", "exile"] as const).map((z) => (
							<Button
								key={z}
								size="sm"
								variant={which === z ? "default" : "outline"}
								onClick={() => setWhich(z)}
							>
								{z === "graveyard" ? (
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
									{j.name} · {counts(j.id, which)}
								</Button>
							))}
					</div>
				)}
				<CardGrid
					cards={cards}
					initialFilter="all"
					separatorBefore={which === "graveyard" || which === "exile" ? round : undefined}
					buttons={ZONE_BUTTONS.filter((x) => x !== which)}
					notInMenu={which}
					// The battlefield belongs to whoever moves: stealing from someone's graveyard brings
					// it to yours.
					onSend={(id, target) => send(id, target, null)}
				/>
			</AdaptiveDialog>
		</Dialog>
	);
}
