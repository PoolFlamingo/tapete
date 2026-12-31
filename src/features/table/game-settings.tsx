import { useDraggable, useDroppable } from "@dnd-kit/core";
import type { Format } from "@/bindings/Format";
import type { MulliganMode } from "@/bindings/MulliganMode";
import { NumberField, Row, SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { TEAM_COLORS } from "./colors";
import { CombatSwitch } from "./combat-switch";
import {
	archenemySeat,
	type BestOf,
	type LocalSettings,
	type LocalTeamMode,
	MAX_TEAMS,
	playsMatches,
	teamsProblem,
} from "./local-config";
import { PhasesSwitch } from "./phases-switch";
import { SharedTaxSwitch } from "./shared-tax-switch";
import { UnidentifiedSwitch } from "./unidentified-switch";

/**
 * **The settings of a multiplayer game** shared by the local game and the online
 * waiting room: how many games, how team play works and who starts. Each dialog
 * sets the seats (with their name and deck), which do not have the same things.
 */

/** What a seat is called in the choice lists (name, or "Player n"). */
export type SeatNamer = (i: number) => string;

type Settings = {
	settings: LocalSettings;
	onChange: (c: Partial<LocalSettings>) => void;
};

/** The «Players» tab, below the seats: how team play works. */
export function TeamSettings({
	settings,
	onChange,
	seats,
	seatName,
}: Settings & {
	/** How many seats there are. */
	seats: number;
	seatName: SeatNamer;
}) {
	const { t } = useLang();
	const byTeams = settings.mode === "teams";
	return (
		<>
			<Row
				label={t("Teams")}
				help={t(
					"Two-Headed Giant (2HG) is a team format: teams of two players share a single life total.",
				)}
			>
				<SelectField<LocalTeamMode>
					width="w-56"
					value={settings.mode}
					onChange={(mode) => onChange({ mode: mode })}
					options={[
						{ value: "none", label: t("No teams") },
						{ value: "teams", label: t("By teams") },
						{ value: "twoHeaded", label: t("Two-Headed Giant") },
						{ value: "archenemy", label: t("An archenemy against everyone") },
					]}
				/>
			</Row>
			{settings.mode === "archenemy" && (
				<Row label={t("Archenemy")}>
					<SelectField<string>
						value={String(archenemySeat(settings, seats))}
						onChange={(v) => onChange({ archenemy: Number(v) })}
						options={Array.from({ length: seats }, (_, i) => ({
							value: String(i),
							label: seatName(i),
						}))}
					/>
				</Row>
			)}
			{byTeams && (
				<>
					<SwitchRow
						label={t("Friendly fire")}
						help={t("“Each opponent” effects also hit your teammates.")}
						value={settings.friendlyFire}
						onChange={(friendlyFire) => onChange({ friendlyFire: friendlyFire })}
					/>
					<SwitchRow
						label={t("Shared life")}
						help={t("Each team has a single life total, shared by all its players.")}
						value={settings.sharedLife}
						onChange={(sharedLife) => onChange({ sharedLife: sharedLife })}
					/>
				</>
			)}
			{settings.mode !== "none" && (
				<SwitchRow
					label={t("Teammates see each other's hand")}
					help={t(
						"Players on the same team see each other's hand without asking. Everyone else only sees the card backs.",
					)}
					value={settings.teammateHand}
					onChange={(teammateHand) => onChange({ teammateHand: teammateHand })}
				/>
			)}
			{settings.mode === "archenemy" && (
				<p className="text-xs text-muted-foreground">
					{t(
						"The archenemy starts with 40 life and sets the schemes of their deck in motion; everyone else plays together against them.",
					)}
				</p>
			)}
			{settings.mode === "twoHeaded" && (
				<p className="text-xs text-muted-foreground">
					{t("Teams are the pairs in order: 1 and 2, 3 and 4…")}
				</p>
			)}
		</>
	);
}

/** The «Game» tab: what is played and with which rules. */
export function GameRules({ settings, onChange, format }: Settings & { format: Format }) {
	const { t } = useLang();
	return (
		<>
			{playsMatches(format) && (
				<Row label={t("Games")}>
					<SelectField<string>
						value={String(settings.bestOf)}
						onChange={(v) => onChange({ bestOf: Number(v) as BestOf })}
						options={[
							{ value: "1", label: t("Single game") },
							{ value: "3", label: t("Best of 3") },
							{ value: "5", label: t("Best of 5") },
						]}
					/>
				</Row>
			)}
			<SwitchRow
				label={t("Planechase")}
				help={t(
					"A shared deck with the planes of the decks, the active plane on the table and the planar die.",
				)}
				value={settings.planechase}
				onChange={(planechase) => onChange({ planechase })}
			/>
			{format === "commander" && (
				<SharedTaxSwitch
					value={settings.sharedTax}
					onChange={(sharedTax) => onChange({ sharedTax })}
				/>
			)}
			<UnidentifiedSwitch
				value={settings.unidentified}
				onChange={(unidentified) => onChange({ unidentified })}
			/>
			<SwitchRow
				label={t("Change deck between games")}
				help={t(
					"When a game ends, each player can choose another deck or list for the next one. The others are told.",
				)}
				value={settings.deckChange}
				onChange={(deckChange) => onChange({ deckChange })}
			/>
		</>
	);
}

/** The «Assists» tab: what the table does for the players. */
export function GameAssists({ settings, onChange }: Settings) {
	const { t } = useLang();
	return (
		<>
			<SwitchRow
				label={t("Draw at the start of the turn")}
				help={t(
					"Each player draws a card by themselves when their turn starts. Off, a «Draw» button appears for a few seconds instead.",
				)}
				value={settings.drawAtStart}
				onChange={(drawAtStart) => {
					useUi.getState().setTableSettings({ drawAtStart });
					onChange({ drawAtStart });
				}}
			/>
			<PhasesSwitch value={settings.steps} onChange={(steps) => onChange({ steps })} />
			<CombatSwitch value={settings.combat} onChange={(combat) => onChange({ combat })} />
		</>
	);
}

/** The starting life and the mulligan. */
export function LifeAndMulligan({
	life,
	onLife,
	mulligan,
	onMulligan,
}: {
	life: number;
	onLife: (v: number | null) => void;
	mulligan: MulliganMode;
	onMulligan: (m: MulliganMode) => void;
}) {
	const { t } = useLang();
	return (
		<>
			<Row label={t("Life##plural")}>
				<NumberField value={life} onChange={onLife} min={1} max={999} step={1} />
			</Row>
			<Row label={t("Mulligan")}>
				<SelectField<MulliganMode>
					value={mulligan}
					onChange={onMulligan}
					options={[
						{ value: "london", label: t("London") },
						{ value: "londonFirstFree", label: t("London, first one free") },
						{ value: "friendly", label: t("Friendly") },
						{ value: "free", label: t("Free") },
					]}
				/>
			</Row>
		</>
	);
}

/** "Starts": at random or a seat. */
export function StartingPlayerRow({
	settings,
	onChange,
	seats,
	seatName,
}: {
	settings: LocalSettings;
	onChange: (c: Partial<LocalSettings>) => void;
	seats: number;
	seatName: SeatNamer;
}) {
	const { t } = useLang();
	return (
		<Row label={t("Goes first")}>
			<SelectField<string>
				value={settings.first === null ? "random" : String(settings.first)}
				onChange={(v) => onChange({ first: v === "random" ? null : Number(v) })}
				options={[
					{ value: "random", label: t("At random") },
					...Array.from({ length: seats }, (_, i) => ({
						value: String(i),
						label: seatName(i),
					})),
				]}
			/>
		</Row>
	);
}

/** What prevents starting with these teams, said in one sentence (or nothing). */
export function TeamsWarning({
	seats,
	mode,
}: {
	seats: { team: number | null }[];
	mode: LocalTeamMode;
}) {
	const { t } = useLang();
	const problem = teamsProblem(seats, mode);
	if (!problem) return null;
	return (
		<p className="text-xs text-amber-500">
			{problem === "twoHeadedPairs"
				? t("Two-Headed Giant needs 4 or more players, in an even number.")
				: t("At least one team needs two or more players.")}
		</p>
	);
}

/** A seat's team, with its color. */
export function TeamSelector({
	team,
	onChange,
}: {
	team: number | null;
	onChange: (e: number | null) => void;
}) {
	const { t } = useLang();
	return (
		<>
			<SelectField<string>
				value={team === null ? "-" : String(team)}
				onChange={(v) => onChange(v === "-" ? null : Number(v))}
				width="w-32"
				ariaLabel={t("Team")}
				options={[
					{ value: "-", label: t("No team") },
					...TEAM_COLORS.slice(0, MAX_TEAMS).map((_, e) => ({
						value: String(e),
						label: t("Team {n}", { n: e + 1 }),
					})),
				]}
			/>
			{team !== null && (
				<span className="size-3 shrink-0 rounded-full" style={{ background: TEAM_COLORS[team] }} />
			)}
		</>
	);
}

/**
 * A seat row that is dragged by its handle and accepts another being dropped on
 * it: the dropped one takes its place and the others shift. With a finger it
 * also has the up and down buttons (`alMover` says whether it can; they are
 * given by `orderAfterShift`).
 */
export function SortableRow({
	i,
	label,
	children,
	onMove,
}: {
	i: number;
	label: string;
	children: React.ReactNode;
	onMove?: { upload: (() => void) | null; download: (() => void) | null };
}) {
	const { t } = useLang();
	const origin = useDraggable({ id: i });
	const destination = useDroppable({ id: i });
	const m = origin.transform;
	return (
		<div
			ref={destination.setNodeRef}
			className={cn(
				"flex items-center gap-1.5 rounded-lg",
				destination.isOver && "bg-primary/10",
				origin.isDragging && "relative z-10 bg-card shadow-lg",
			)}
			style={m ? { transform: `translate3d(${m.x}px, ${m.y}px, 0)` } : undefined}
		>
			<button
				type="button"
				ref={origin.setNodeRef}
				{...origin.listeners}
				{...origin.attributes}
				aria-label={label}
				className="flex size-6 shrink-0 cursor-grab touch-none items-center justify-center rounded text-muted-foreground hover:bg-accent active:cursor-grabbing [[data-touch]_&]:size-11"
			>
				<Icon icon="lucide:grip-vertical" className="size-3.5" />
			</button>
			{/* With many things in the row (on a phone), what does not fit goes to the line below. */}
			<div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">{children}</div>
			{onMove && (
				<span className="hidden shrink-0 [[data-touch]_&]:flex">
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Move up")}
						disabled={!onMove.upload}
						onClick={() => onMove.upload?.()}
					>
						<Icon icon="lucide:chevron-up" className="size-4" />
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Move down")}
						disabled={!onMove.download}
						onClick={() => onMove.download?.()}
					>
						<Icon icon="lucide:chevron-down" className="size-4" />
					</Button>
				</span>
			)}
		</div>
	);
}
