import type { Intensity } from "@/bindings/Intensity";
import { FieldSection, Row, SelectField, SliderRow, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { INTENSITIES_3D, type Intensity3d } from "@/features/table/depth";
import { PERFORMANCE_MODE } from "@/features/table/fps";
import { GhostsNoticeSwitch } from "@/features/table/ghosts/ghosts-switch";
import { INTENSITIES } from "@/features/table/sparring/texts";
import { useMobileTable } from "@/features/table/table-format";
import { type DiceLevel, useUi } from "@/stores/ui-store";
import { DiceSettings } from "./dice-look";
import { NetIdentity } from "./net-identity";

/** The name of each level of the 3D effect (source strings for `t()`). */
const NAMES_3D: Record<Intensity3d, string> = {
	soft: markForTranslation("Soft"),
	medium: markForTranslation("Medium##average"),
	strong: markForTranslation("Strong##intensity"),
	extreme: markForTranslation("Extreme"),
};

/**
 * **Settings > Table** (`capturas/pablo/19.jpg`): playing, board, dice and coins (look,
 * `dice-look.tsx`), sounds (each kind with its switch, plus a volume) and performance.
 */
export function TableSettings({
	fixed = false,
	inGame = false,
}: {
	fixed?: boolean;
	/** Inside the game (`table/dialogs/settings.tsx`): without the network identity, which cannot
	 *  be changed with a game open. */
	inGame?: boolean;
}) {
	const { t } = useLang();
	const m = useUi((s) => s.table);
	const set = useUi((s) => s.setTableSettings);
	const mobile = useMobileTable();
	const performanceMode = () => set(PERFORMANCE_MODE);
	return (
		<FieldSection
			id="ajustes-mesa"
			title={t("Game table")}
			icon={<Icon icon="lucide:swords" className="size-3.5" />}
			openAtStart={false}
			fixed={fixed}
		>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Play")}</h4>
			<SwitchRow
				label={t("Offer what a card gives when it enters")}
				help={t(
					"The bonuses and keywords its text gives to others, ready to apply with one tap. They are always in the card's menu too.",
				)}
				value={m.offerBonus}
				onChange={(v) => set({ offerBonus: v })}
			/>
			<SwitchRow
				label={t("Show the ghost's life in solo games")}
				value={m.ghost}
				onChange={(v) => set({ ghost: v })}
			/>
			<GhostsNoticeSwitch />
			<SwitchRow
				label={t("In online games, see how the others move and show them my cursor")}
				value={m.liveMovement}
				onChange={(v) => set({ liveMovement: v })}
			/>
			{/* One setting per form factor: on mobile, on by default; on desktop, off. */}
			<SwitchRow
				label={mobile ? t("Follow the active player") : t("Follow the player whose turn it is")}
				value={mobile ? m.followTurnLocal : m.followTurnDesktop}
				onChange={(v) => set(mobile ? { followTurnLocal: v } : { followTurnDesktop: v })}
			/>
			<SwitchRow
				label={t("Wheel when drawing who goes first")}
				value={m.startingRoulette}
				onChange={(v) => set({ startingRoulette: v })}
			/>
			<SwitchRow
				label={t("«Wait!» button when another player casts")}
				value={m.waitButton}
				onChange={(v) => set({ waitButton: v })}
			/>
			<Row label={t("Sparring when starting solo")}>
				<SelectField<Intensity>
					value={m.sparring}
					onChange={(v) => set({ sparring: v })}
					options={INTENSITIES.map((i) => ({ value: i.value, label: t(i.name) }))}
				/>
			</Row>
			<SwitchRow
				label={t("Long press opens the card menu")}
				value={m.holdToOpenMenu}
				onChange={(v) => set({ holdToOpenMenu: v })}
			/>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Board")}</h4>
			<SliderRow
				label={t("Size of battlefield cards")}
				value={m.cardSize}
				onChange={(v) => set({ cardSize: v })}
				min={25}
				max={200}
				step={5}
				suffix=" %"
			/>
			<SliderRow
				label={t("Size of the large view")}
				value={m.largeView}
				onChange={(v) => set({ largeView: v })}
				min={200}
				max={500}
				step={10}
				suffix=" px"
			/>
			<SwitchRow
				label={t("Status panel next to the large view")}
				value={m.statusPanel}
				onChange={(v) => set({ statusPanel: v })}
			/>
			<SwitchRow
				label={t("3D effect: dragged cards lift off and your hand has depth")}
				value={m.effect3d}
				onChange={(v) => set({ effect3d: v })}
			/>
			{m.effect3d && (
				<Row label={t("3D effect depth")}>
					<SelectField<Intensity3d>
						value={m.intensity3d}
						onChange={(v) => set({ intensity3d: v })}
						options={INTENSITIES_3D.map((i) => ({ value: i, label: t(NAMES_3D[i]) }))}
					/>
				</Row>
			)}
			<DiceSettings />
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Sounds")}</h4>
			<SwitchRow
				label={t("Dice and coin sounds")}
				value={m.diceSounds}
				onChange={(v) => set({ diceSounds: v })}
			/>
			<SwitchRow
				label={t("Card sounds (shuffle, draw, tap, play)")}
				value={m.cardSounds}
				onChange={(v) => set({ cardSounds: v })}
			/>
			<SwitchRow
				label={t("Sound when the turn passes and when it's yours")}
				value={m.turnSounds}
				onChange={(v) => set({ turnSounds: v })}
			/>
			<SwitchRow
				label={t("Sound for messages and the sparring ghost")}
				value={m.chatSounds}
				onChange={(v) => set({ chatSounds: v })}
			/>
			<SwitchRow
				label={t("Sounds and dice in replays")}
				value={m.replayEffects}
				onChange={(v) => set({ replayEffects: v })}
			/>
			<SliderRow
				label={t("Volume")}
				value={m.volume}
				onChange={(v) => set({ volume: v })}
				min={0}
				max={100}
				step={5}
				suffix=" %"
			/>
			{!inGame && <NetIdentity />}
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
				{t("Performance")}
			</h4>
			<Row label={t("Battlefield image quality")}>
				<SelectField<string>
					value={String(m.quality)}
					onChange={(v) => set({ quality: Number(v) as 146 | 244 | 488 })}
					options={[
						{ value: "146", label: t("Low") },
						{ value: "244", label: t("Medium##average") },
						{ value: "488", label: t("High") },
					]}
				/>
			</Row>
			<Row label={t("Dice and coins")}>
				<SelectField<DiceLevel>
					value={m.dice}
					onChange={(v) => set({ dice: v })}
					options={[
						{ value: "auto", label: t("Automatic") },
						{ value: "3d", label: t("3D with physics") },
						{ value: "css", label: t("Light 3D") },
						{ value: "2d", label: t("2D") },
					]}
				/>
			</Row>
			<SwitchRow
				label={t("Reduce animations")}
				value={m.reduceMotion}
				onChange={(v) => set({ reduceMotion: v })}
			/>
			<SwitchRow label={t("Shadows")} value={m.shadows} onChange={(v) => set({ shadows: v })} />
			<SwitchRow label={t("Frame rate counter")} value={m.fps} onChange={(v) => set({ fps: v })} />
			<button
				type="button"
				onClick={performanceMode}
				className="self-start text-xs text-primary underline-offset-2 hover:underline"
			>
				{t("Performance mode (everything at minimum)")}
			</button>
		</FieldSection>
	);
}
