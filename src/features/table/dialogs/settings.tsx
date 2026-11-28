import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { TableSettings } from "@/features/settings/table";
import { useNet } from "@/stores/net-store";
import { useScreen } from "../screen";

const close = () => useScreen.getState().abrir(null);

/**
 * **Table settings mid-game**: the same as in Settings > Table
 * (`settings/table.tsx`, which apply immediately) and the playmat, without
 * leaving the game. The playmat is taken into the game
 * (`table_playmat_in_game`) and the other players receive it as one more event;
 * the rest is per screen.
 */
export function TableSettingsDialog() {
	const { t } = useLang();
	const plays = useNet((s) => s.papel) !== "espectador";
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Table settings")}</DialogTitle>
					<DialogDescription>
						{t("Changes apply right away. The other players will also see your playmat.")}
					</DialogDescription>
				</DialogHeader>
				<DialogCuerpo>
					<div className="flex flex-col gap-2.5 p-1">
						{plays && (
							<Button
								size="sm"
								variant="outline"
								className="self-start"
								onClick={() => useScreen.getState().abrir({ tipo: "tapete" })}
							>
								<Icon icon="lucide:image" className="size-3.5" />
								{t("Change playmat…")}
							</Button>
						)}
						<TableSettings fija enPartida />
					</div>
				</DialogCuerpo>
			</AdaptiveDialog>
		</Dialog>
	);
}
