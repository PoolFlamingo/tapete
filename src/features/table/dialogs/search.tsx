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
import { useFormFactor } from "@/lib/form-factor";
import { useTable } from "@/stores/table-store";
import { destination, moveCards, perform, positions } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { performFor } from "../operations";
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

/**
 * The cards that have been put on top of the library (in order, the last one on
 * the very top) after moving `id` to `zone`: it is added if it goes on top and
 * removed if it goes elsewhere.
 */
export function topAfterTaking(top: CardId[], id: CardId, zone: Zone): CardId[] {
	const without = top.filter((x) => x !== id);
	return zone === "library" ? [...without, id] : without;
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
 * the battlefield…). For searching the library and for viewing the graveyard,
 * exile, command or sideboard.
 */
function CardGrid({
	cards,
	initialFilter,
	actions,
	separatorBefore,
}: {
	cards: CardView[];
	initialFilter: SearchFilter["kind"];
	actions: (c: CardView) => React.ReactNode;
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
			<div key={c.id} className="flex w-32 flex-col gap-1">
				<div className="h-[178px] overflow-hidden rounded-card" {...enlargeHandlers(c.id)}>
					<CardImage image={visibleFace(c, true)} width={244} name={c.origin?.name} />
				</div>
				<div className="flex flex-wrap justify-center gap-1">{actions(c)}</div>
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

function CardButton({
	help,
	onClick,
	children,
}: {
	help: string;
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
	const takeOut = (id: CardId, zone: Zone, s = positions.top) => {
		setTakenOut(true);
		setTop((a) => topAfterTaking(a, id, zone));
		void moveCards([id], destination(zone, s, zone === "battlefield" ? from : null));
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
					actions={(c) => (
						<>
							<CardButton help={t("Hand")} onClick={() => takeOut(c.id, "hand")}>
								<Icon icon="lucide:hand" className="size-3" />
							</CardButton>
							<CardButton help={t("Battlefield")} onClick={() => takeOut(c.id, "battlefield")}>
								<Icon icon="lucide:layout-grid" className="size-3" />
							</CardButton>
							<CardButton help={t("Top")} onClick={() => takeOut(c.id, "library", positions.top)}>
								<Icon icon="lucide:arrow-up-to-line" className="size-3" />
							</CardButton>
							<CardButton help={t("Graveyard")} onClick={() => takeOut(c.id, "graveyard")}>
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
	graveyard: markForTranslation("Graveyard"),
	exile: markForTranslation("Exile"),
	command: markForTranslation("Command zone"),
	sideboard: markForTranslation("Sideboard"),
};

/** View the graveyard, exile, command or sideboard, with the "Before" separator. */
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
	// The battlefield belongs to whoever moves: stealing from someone's graveyard brings it to yours.
	const a = (id: CardId, z: Zone, s = positions.top) =>
		void moveCards([id], destination(z, s, null));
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
					actions={(c) => (
						<>
							<CardButton help={t("Hand")} onClick={() => a(c.id, "hand")}>
								<Icon icon="lucide:hand" className="size-3" />
							</CardButton>
							<CardButton help={t("Battlefield")} onClick={() => a(c.id, "battlefield")}>
								<Icon icon="lucide:layout-grid" className="size-3" />
							</CardButton>
							{which !== "graveyard" && (
								<CardButton help={t("Graveyard")} onClick={() => a(c.id, "graveyard")}>
									<Icon icon="game-icons:tombstone" className="size-3" />
								</CardButton>
							)}
							{which !== "exile" && (
								<CardButton help={t("Exile")} onClick={() => a(c.id, "exile")}>
									<Icon icon="lucide:trash-2" className="size-3" />
								</CardButton>
							)}
							<CardButton help={t("Bottom")} onClick={() => a(c.id, "library", positions.bottom)}>
								<Icon icon="lucide:arrow-down-to-line" className="size-3" />
							</CardButton>
						</>
					)}
				/>
			</AdaptiveDialog>
		</Dialog>
	);
}
