import type { ReactNode } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Zone } from "@/bindings/Zone";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuLabel,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { COLORS } from "../colors";
import { revealedTopCard } from "../library-top";
import * as op from "../operations";
import { askNumber, useScreen } from "../screen";
import { shortcutKeyFor } from "../shortcuts";
import { actingSeat } from "../turn-control-logic";

function ShortcutHint({ context, name }: { context: "library" | "table"; name: string }) {
	const keyName = shortcutKeyFor(context, name);
	return keyName ? <ContextMenuShortcut>{keyName}</ContextMenuShortcut> : null;
}

/** The library menu (`capturas/pablo/10–11`, `14`). */
export function LibraryMenu({ player, children }: { player: PlayerId; children: ReactNode }) {
	const { t } = useLang();
	const me = useTable((s) => s.me ?? 0);
	const name = useTable((s) => s.players[player]?.name ?? "");
	const revealed = useTable((s) => s.players[player]?.topRevealed ?? false);
	// The top card is face up because of a reveal (not because of playing that way): it can be unrevealed.
	const isTopSeen = useTable((s) => revealedTopCard(s, player)?.revealed ?? false);
	// In someone else's library, what is done is on their behalf (or the player looks at it).
	const isOthers = player !== me;
	const viewOnly = useNet((s) => s.role === "spectator");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				{isOthers && (
					<ContextMenuLabel className="text-xs">
						{t("{who}'s library", { who: name })}
					</ContextMenuLabel>
				)}
				<ContextMenuItem onSelect={() => op.drawCards(1, player)}>
					<Icon icon="lucide:hand" />
					{t("Draw")}
					<ShortcutHint context="library" name="Draw" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Draw how many"), 2, (n) => op.drawCards(n, player))}
				>
					<Icon icon="lucide:hand" />
					{t("Draw several…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Mill how many"), 1, (n) => op.mill(n, player))}
				>
					<Icon icon="game-icons:tombstone" />
					{t("Mill…")}
					<ShortcutHint context="library" name="Mill" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { type: "manifest", n: 1 })}>
					<Icon icon="lucide:eye-off" />
					{t("Manifest")}
				</ContextMenuItem>
				<ContextMenuSub>
					<ContextMenuSubTrigger>
						<Icon icon="lucide:trash-2" />
						{t("Exile the top card")}
					</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						<ContextMenuItem onSelect={() => op.exileFromTop("normal", 1, player)}>
							{t("Face up")}
							<ShortcutHint context="library" name="Exile the top card" />
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => op.exileFromTop("faceDown", 1, player)}>
							{t("Face down (you can look at it)")}
							<ShortcutHint context="library" name="Exile the top card face down" />
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => op.exileFromTop("hidden", 1, player)}>
							{t("Hidden (no one sees it)")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Exile how many"), 2, (n) => op.exileFromTop("normal", n, player))
							}
						>
							{t("Several face up…")}
						</ContextMenuItem>
					</ContextMenuSubContent>
				</ContextMenuSub>
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.look("look", "top", player)}>
					<Icon icon="lucide:eye" />
					{t("Look at the top cards…")}
					<ShortcutHint context="library" name="Look at the top card" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("look", "bottom", player)}>
					<Icon icon="lucide:arrow-down-to-line" />
					{t("Look at the bottom cards…")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("scry", "top", player)}>
					<Icon icon="lucide:eye" />
					{t("Scry…")}
					<ShortcutHint context="library" name="Scry" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("surveil", "top", player)}>
					<Icon icon="lucide:eye" />
					{t("Surveil…")}
					<ShortcutHint context="library" name="Surveil" />
				</ContextMenuItem>
				{/* Playing and revealing to cast belong to the caster: always on your own library. */}
				{!isOthers && (
					<>
						<ContextMenuItem onSelect={() => op.playTop(player)}>
							<Icon icon="game-icons:card-play" />
							{t("Play the top card")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => useScreen.getState().open({ kind: "reveal", preset: "cascade" })}
						>
							<Icon icon="lucide:sparkles" />
							{t("Cascade, several times…")}
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "reveal" })}>
							<Icon icon="lucide:sparkles" />
							{t("Reveal and cast… (Cascade, Discover)")}
						</ContextMenuItem>
					</>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.search("all", player)}>
					<Icon icon="lucide:search" />
					{t("Search for a card")}
					<ShortcutHint context="library" name="Search for a card" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.search("land", player)}>
					<Icon icon="lucide:trees" />
					{t("Search for a land")}
					<ShortcutHint context="library" name="Search for a land" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { type: "revealTop", n: 1 })}>
					<Icon icon="lucide:eye" />
					{t("Reveal the top card")}
				</ContextMenuItem>
				{/* Only its owner stops revealing it: nobody covers what someone else shows. */}
				{isTopSeen && !isOthers && (
					<ContextMenuItem onSelect={() => op.performFor(player, { type: "hideTop", n: 1 })}>
						<Icon icon="lucide:eye-off" />
						{t("Stop revealing the top card")}
					</ContextMenuItem>
				)}
				{/* On someone else's, setting it yes (Lantern of Insight); removing it is up to its owner. */}
				{(!isOthers || !revealed) && (
					<ContextMenuItem
						onSelect={() =>
							op.performFor(player, { type: "playWithTopRevealed", value: !revealed })
						}
					>
						{revealed ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
						{revealed
							? t("Stop playing with the top card revealed")
							: t("Play with the top card revealed")}
					</ContextMenuItem>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.shuffle(player)}>
					<Icon icon="lucide:shuffle" />
					{t("Shuffle")}
					<ShortcutHint context="library" name="Shuffle" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { type: "wheel", draw: null })}>
					<Icon icon="lucide:refresh-cw" />
					{t("Wheel (hand to the bottom, shuffle and draw as many)")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}

/** The graveyard, exile or command menu: view it and actions on all at once. */
export function ZoneMenu({
	zone,
	player,
	children,
}: {
	zone: Zone;
	player: PlayerId;
	children: ReactNode;
}) {
	const { t } = useLang();
	const show = () => useScreen.getState().open({ kind: "zone", player: player, zone: zone });
	const bulk = zone === "graveyard" || zone === "exile";
	const viewOnly = useNet((s) => s.role === "spectator");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuItem onSelect={show}>
					<Icon icon="lucide:grid-3x3" />
					{t("Preview")}
				</ContextMenuItem>
				{bulk && (
					<>
						<ContextMenuSub>
							<ContextMenuSubTrigger>
								<Icon icon="game-icons:rolling-dices" />
								{t("One at random…")}
							</ContextMenuSubTrigger>
							<ContextMenuSubContent className="text-xs">
								{(
									[
										["hand", markForTranslation("To hand")],
										["battlefield", markForTranslation("To battlefield")],
										["exile", markForTranslation("To exile")],
									] as [Zone, string][]
								)
									.filter(([a]) => a !== zone)
									.map(([a, name]) => (
										<ContextMenuItem
											key={a}
											onSelect={() =>
												op.performFor(player, {
													type: "randomFrom",
													zone: zone,
													to: a,
													filter: {
														nonLand: false,
														supertype: null,
														kind: null,
														cmc: null,
														colors: [],
														name: null,
													},
												})
											}
										>
											{t(name)}
										</ContextMenuItem>
									))}
							</ContextMenuSubContent>
						</ContextMenuSub>
						<ContextMenuItem
							onSelect={() => op.performFor(player, { type: "shuffleAllIn", zone: zone })}
						>
							<Icon icon="lucide:shuffle" />
							{t("Shuffle all into library")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => op.performFor(player, { type: "allToBottomRandom", zone: zone })}
						>
							<Icon icon="lucide:arrow-down-to-line" />
							{t("All to the bottom, in random order")}
						</ContextMenuItem>
						{zone !== "exile" && (
							<ContextMenuItem
								onSelect={() => op.performFor(player, { type: "exileAll", zone: zone })}
							>
								<Icon icon="lucide:trash-2" />
								{t("Exile them all")}
							</ContextMenuItem>
						)}
					</>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}

/** The empty battlefield menu (`capturas/pablo/18`). */
export function BattlefieldMenu({
	player,
	children,
	position,
}: {
	/** Whose battlefield it is (the one being viewed). */
	player: PlayerId;
	children: ReactNode;
	/** Where the menu was opened, as an engine position (for the marker). */
	position: () => { x: number; y: number };
}) {
	const { t } = useLang();
	const viewOnly = useNet((s) => s.role === "spectator");
	// Someone else's protected battlefield (over the network): neither untap nor arrange it (the engine rejects it).
	const closed = useTable(
		(s) =>
			s.options?.othersBattlefieldProtected === true &&
			actingSeat(s) !== player &&
			!s.options.everyoneTouchesEverything,
	);
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-60 text-xs">
				{!closed && (
					<ContextMenuItem onSelect={() => op.untapAll(player)}>
						<Icon icon="lucide:rotate-ccw" />
						{t("Untap all")}
						<ShortcutHint context="table" name="Untap all" />
					</ContextMenuItem>
				)}
				<ContextMenuItem
					onSelect={() => {
						const m = useTable.getState();
						m.select(m.zones[`${player}:battlefield`]?.cards ?? []);
					}}
				>
					<Icon icon="lucide:mouse-pointer-click" />
					{t("Select all##everything")}
					<ShortcutHint context="table" name="Select the whole battlefield" />
				</ContextMenuItem>
				{!closed && (
					<ContextMenuItem onSelect={() => op.performFor(player, { type: "arrange" })}>
						<Icon icon="lucide:layout-grid" />
						{t("Arrange the battlefield")}
					</ContextMenuItem>
				)}
				{!closed && (
					<ContextMenuItem onSelect={() => op.performFor(player, { type: "pileLands" })}>
						<Icon icon="lucide:layers" />
						{t("Pile lands by colour")}
					</ContextMenuItem>
				)}
				<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "tokens", to: player })}>
					<Icon icon="lucide:square-stack" />
					{t("Create token…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen.getState().open({ kind: "zone", player: player, zone: "graveyard" })
					}
				>
					<Icon icon="game-icons:tombstone" />
					{t("Graveyards and exile")}
				</ContextMenuItem>
				{useTable.getState().me !== null && (
					<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "arrows" })}>
						<Icon icon="game-icons:on-target" />
						{t("My arrows…")}
					</ContextMenuItem>
				)}
				<ContextMenuItem onSelect={() => perform({ type: "removeArrows", from: null })}>
					<Icon icon="lucide:unlink" />
					{t("Remove my arrows")}
				</ContextMenuItem>
				{useTable.getState().me !== null && (
					<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "note", card: null })}>
						<Icon icon="lucide:sticky-note" />
						{t("Add note…")}
					</ContextMenuItem>
				)}
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Place a marker here")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						<div className="grid grid-cols-8 gap-1 p-1.5">
							{COLORS.map((color, i) => (
								<button
									key={color}
									type="button"
									aria-label={color}
									onClick={() =>
										void perform({
											type: "putMarker",
											battlefieldOf: player,
											pos: position(),
											color: i,
											size: "M",
										})
									}
									className="size-5 rounded-full ring-1 ring-white/20"
									style={{ background: color }}
								/>
							))}
						</div>
					</ContextMenuSubContent>
				</ContextMenuSub>
			</ContextualContent>
		</ContextMenu>
	);
}

/**
 * **The menu of another player's hand**: look at it (Peek, Thoughtseize: its
 * cards are seen face up in their place and, being seen, can be moved, e.g. to
 * the graveyard), make them discard at random or entirely, have them show it to
 * everyone (Telepathy) or draw. It all ends up in the log.
 */
export function OtherHandMenu({ player, children }: { player: PlayerId; children: ReactNode }) {
	const { t } = useLang();
	const name = useTable((s) => s.players[player]?.name ?? "");
	const looking = useTable((s) => (s.zones[`${player}:hand`]?.visible.length ?? 0) > 0);
	const revealed = useTable((s) => s.players[player]?.handRevealed ?? false);
	const viewOnly = useNet((s) => s.role === "spectator");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuLabel className="text-xs">{t("{who}'s hand", { who: name })}</ContextMenuLabel>
				<ContextMenuItem onSelect={() => op.lookAtHand(player, !looking)}>
					{looking ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
					{looking ? t("Stop looking at their hand") : t("Look at their hand")}
				</ContextMenuItem>
				{/* Having them show it, yes (Telepathy); ceasing to show it is theirs (the engine rejects it). */}
				{!revealed && (
					<ContextMenuItem
						onSelect={() => op.performFor(player, { type: "revealHand", value: true })}
					>
						<Icon icon="lucide:eye" />
						{t("Make them reveal their hand")}
					</ContextMenuItem>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem
					onSelect={() =>
						askNumber(t("Discard how many at random"), 1, (n) =>
							op.performFor(player, { type: "discard", mode: { type: "random", value: n } }),
						)
					}
				>
					<Icon icon="game-icons:rolling-dices" />
					{t("Make them discard at random…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => op.performFor(player, { type: "discard", mode: { type: "all" } })}
				>
					<Icon icon="lucide:trash-2" />
					{t("Make them discard their hand")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Draw how many"), 1, (n) => op.drawCards(n, player))}
				>
					<Icon icon="lucide:hand" />
					{t("Make them draw…")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}
