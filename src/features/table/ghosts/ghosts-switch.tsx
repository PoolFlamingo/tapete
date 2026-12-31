import type { Pressure } from "@/bindings/Pressure";
import { Row, SelectField, SwitchRow } from "@/components/fields";
import { markForTranslation, useLang } from "@/components/language-provider";
import { useUi } from "@/stores/ui-store";

const PRESSURES: { value: Pressure; name: string }[] = [
	{ value: "gentle", name: markForTranslation("Light##weight") },
	{ value: "realistic", name: markForTranslation("Realistic") },
	{ value: "ruthless", name: markForTranslation("Cutthroat") },
];

/** Whether the table says what they do in their turn: only this screen, so also during the game. */
export function GhostsNoticeSwitch() {
	const { t } = useLang();
	const value = useUi((s) => s.table.ghostsNotice);
	return (
		<SwitchRow
			label={t("Say what the ghosts do")}
			help={t(
				"For a moment, when you pass the turn: the creatures they play and who they attack. Without it, it is only in the log. If they attack you, you are always told.",
			)}
			value={value}
			onChange={(v) => useUi.getState().setTableSettings({ ghostsNotice: v })}
		/>
	);
}

/**
 * **The «Ghosts that fight» switch** of a solo game (`Variants.ghosts`), apart from the sparring:
 * one does not turn the other on. It is chosen before the game starts and stays fixed during it;
 * the app remembers the last choice.
 */
export function GhostsSwitch() {
	const { t } = useLang();
	const on = useUi((s) => s.table.ghostsFight);
	const pressure = useUi((s) => s.table.ghostPressure);
	const hurt = useUi((s) => s.table.ghostsHurt);
	const several = useUi((s) => s.table.ghostOpponents > 1);
	return (
		<>
			<SwitchRow
				label={t("Ghosts that fight")}
				help={t(
					"Each ghost has its own side of the table: every turn it plays at most one land, sometimes a mana rock, and the creatures it can pay for. They stay on the table, block your attacks and, when you pass the turn, attack you, your planeswalkers and each other. It turns on the combat assistance, which does the arithmetic, and has nothing to do with the sparring. It can't be changed during the game.",
				)}
				value={on}
				onChange={(v) => useUi.getState().setTableSettings({ ghostsFight: v })}
			/>
			{on && several && (
				<SwitchRow
					label={t("They take life off each other")}
					help={t(
						"When a ghost attacks another one, the damage counts. Without it they attack each other all the same, but only you can put them out.",
					)}
					value={hurt}
					onChange={(v) => useUi.getState().setTableSettings({ ghostsHurt: v })}
				/>
			)}
			{on && (
				<Row
					label={t("Strength of the ghosts")}
					help={t(
						"How much mana and how many creatures their decks have. The middle one is the average of ten real Commander decks.",
					)}
				>
					<SelectField<Pressure>
						value={pressure}
						onChange={(v) => useUi.getState().setTableSettings({ ghostPressure: v })}
						options={PRESSURES.map((p) => ({ value: p.value, label: t(p.name) }))}
					/>
				</Row>
			)}
			{on && <GhostsNoticeSwitch />}
		</>
	);
}
