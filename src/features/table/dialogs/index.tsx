import { useTable } from "@/stores/table-store";
import { PlaymatDialog } from "../playmat-dialog";
import { useScreen } from "../screen";
import { NoteDialog } from "../table-notes";
import { CommanderDamageDialog } from "./commander-damage";
import { FinishDialog } from "./finish";
import { MyArrowsDialog } from "./my-arrows";
import { RandomDialog } from "./random";
import { RevealDialog } from "./reveal";
import { SearchDialog, ZoneDialog } from "./search";
import { TableSettingsDialog } from "./settings";
import {
	CounterDialog,
	EditCountersDialog,
	InspectDialog,
	LabelDialog,
	NumberDialog,
	PtDialog,
	ShortcutsDialog,
	TextDialog,
} from "./small-dialogs";
import { TokensDialog } from "./tokens";
import { LookDialog } from "./viewing";

/** El diálogo de la mesa que esté abierto (uno a la vez) y el de inspeccionar. */
export function TableDialogs({ deckId }: { deckId: string | null }) {
	const d = useScreen((s) => s.dialogo);
	const hasEnded = useTable((s) => s.general?.fin != null);
	return (
		<>
			<InspectDialog />
			{d?.tipo === "numero" && <NumberDialog d={d} />}
			{d?.tipo === "texto" && <TextDialog d={d} />}
			{d?.tipo === "contador" && <CounterDialog cartas={d.cartas} temporal={d.temporal} />}
			{d?.tipo === "editarContadores" && <EditCountersDialog carta={d.carta} />}
			{d?.tipo === "pt" && <PtDialog carta={d.carta} />}
			{d?.tipo === "etiqueta" && <LabelDialog carta={d.carta} />}
			{d?.tipo === "mirar" && <LookDialog d={d} />}
			{d?.tipo === "buscar" && <SearchDialog de={d.de} filtro={d.filtro} />}
			{d?.tipo === "revelar" && <RevealDialog presetInicial={d.preset} />}
			{d?.tipo === "zona" && <ZoneDialog jugador={d.jugador} zona={d.zona} />}
			{d?.tipo === "fichas" && <TokensDialog para={d.para} />}
			{d?.tipo === "azar" && <RandomDialog />}
			{d?.tipo === "terminar" && !hasEnded && <FinishDialog />}
			{d?.tipo === "danoComandante" && <CommanderDamageDialog />}
			{d?.tipo === "atajos" && <ShortcutsDialog />}
			{d?.tipo === "nota" && <NoteDialog carta={d.carta} nota={d.nota} />}
			{d?.tipo === "flechas" && <MyArrowsDialog />}
			{d?.tipo === "ajustes" && <TableSettingsDialog />}
			<PlaymatDialog
				abierto={d?.tipo === "tapete"}
				onCerrar={() => useScreen.getState().abrir(null)}
				deckId={deckId}
				enPartida
			/>
		</>
	);
}
