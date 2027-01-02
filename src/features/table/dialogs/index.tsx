import { useTable } from "@/stores/table-store";
import { ChooseTypeDialog, EditEffectDialog, LinkEffectDialog } from "../linked/effect-dialog";
import { TableEffectsDialog } from "../linked/table-effects";
import { PlaymatDialog } from "../playmat-dialog";
import { ReminderDialog } from "../reminder-ui";
import { useScreen } from "../screen";
import { NoteDialog } from "../table-notes";
import { CombatEffectsDialog, CombatMarkDialog } from "./combat-effects";
import { CommanderDamageDialog } from "./commander-damage";
import { FinishDialog } from "./finish";
import { MyArrowsDialog } from "./my-arrows";
import { OverviewDialog } from "./overview";
import { PileAttackDialog } from "./pile-attack";
import { PtDialog } from "./pt-dialog";
import { RandomDialog } from "./random";
import { RevealDialog } from "./reveal";
import { SearchDialog, ZoneDialog } from "./search";
import { SelectDialog } from "./select-dialog";
import { TableSettingsDialog } from "./settings";
import {
	CounterDialog,
	EditCountersDialog,
	InspectDialog,
	LabelDialog,
	NumberDialog,
	ShortcutsDialog,
	TextDialog,
} from "./small-dialogs";
import { TokensDialog } from "./tokens";
import { LookDialog } from "./viewing";

/** The table dialog that is open (one at a time) and the inspect one. */
export function TableDialogs({ deckId }: { deckId: string | null }) {
	const d = useScreen((s) => s.dialog);
	const hasEnded = useTable((s) => s.general?.end != null);
	return (
		<>
			<InspectDialog />
			{d?.kind === "number" && <NumberDialog d={d} />}
			{d?.kind === "text" && <TextDialog d={d} />}
			{d?.kind === "counter" && <CounterDialog d={d} />}
			{d?.kind === "linkEffect" && <LinkEffectDialog source={d.source} />}
			{d?.kind === "editEffect" && <EditEffectDialog key={d.id} id={d.id} from={d.from} />}
			{d?.kind === "linkType" && <ChooseTypeDialog card={d.card} offer={d.offer} />}
			{d?.kind === "tableEffects" && <TableEffectsDialog card={d.card ?? null} />}
			{d?.kind === "editCounters" && <EditCountersDialog card={d.card} />}
			{d?.kind === "pt" && <PtDialog cards={d.cards} />}
			{d?.kind === "label" && <LabelDialog card={d.card} />}
			{d?.kind === "look" && <LookDialog d={d} />}
			{d?.kind === "search" && <SearchDialog from={d.source} filter={d.filter} />}
			{d?.kind === "reveal" && <RevealDialog initialPreset={d.preset} />}
			{d?.kind === "zone" && <ZoneDialog player={d.player} zone={d.zone} />}
			{d?.kind === "tokens" && <TokensDialog to={d.to} />}
			{d?.kind === "random" && <RandomDialog />}
			{d?.kind === "finish" && !hasEnded && <FinishDialog />}
			{d?.kind === "commanderDamage" && <CommanderDamageDialog />}
			{d?.kind === "shortcuts" && <ShortcutsDialog />}
			{d?.kind === "note" && <NoteDialog card={d.card} note={d.note} />}
			{d?.kind === "reminder" && <ReminderDialog card={d.card} />}
			{d?.kind === "arrows" && <MyArrowsDialog />}
			{d?.kind === "select" && <SelectDialog player={d.player} among={d.among} />}
			{d?.kind === "pileAttack" && <PileAttackDialog pile={d.pile} />}
			{d?.kind === "overview" && <OverviewDialog />}
			{d?.kind === "combatEffects" && <CombatEffectsDialog player={d.player} />}
			{d?.kind === "combatMark" && <CombatMarkDialog cards={d.cards} temporary={d.temporary} />}
			{d?.kind === "settings" && <TableSettingsDialog />}
			<PlaymatDialog
				isOpen={d?.kind === "playmat"}
				onClose={() => useScreen.getState().open(null)}
				deckId={deckId}
				inGame
			/>
		</>
	);
}
