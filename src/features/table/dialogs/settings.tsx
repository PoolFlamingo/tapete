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
 * **Ajustes de la mesa a media partida**: los mismos de Ajustes > Mesa
 * (`settings/mesa.tsx`, que se aplican al momento) y el tapete, sin salir de
 * la partida. El tapete se lleva a la partida (`table_playmat_in_game`) y los
 * demás jugadores lo reciben como un evento más; el resto es de cada pantalla.
 */
export function TableSettingsDialog() {
	const { t } = useLang();
	const plays = useNet((s) => s.papel) !== "espectador";
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Ajustes de la mesa")}</DialogTitle>
					<DialogDescription>
						{t("Cambian al momento. Tu tapete lo verán también los demás jugadores.")}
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
								{t("Cambiar el tapete…")}
							</Button>
						)}
						<TableSettings fija enPartida />
					</div>
				</DialogCuerpo>
			</AdaptiveDialog>
		</Dialog>
	);
}
