import { useState } from "react";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField } from "@/components/fields";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { moveTo } from "./card-actions";

/** «Mover a posición…»: el número de casilla (1 = la primera del deck). */
export function MoveToDialog() {
	const { t } = useLang();
	const dialog = useUi((s) => s.dialogo);
	const ids = dialog?.tipo === "moverA" ? dialog.ids : null;
	const total = useDeck((s) => s.deck?.cards.length ?? 0);
	const [pos, setPos] = useState(1);
	const close = () => useUi.getState().abrir(null);
	return (
		<Dialog open={!!ids} onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog compacto className="sm:max-w-xs" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Mover a posición")}</DialogTitle>
					<DialogDescription>
						{t("De 1 a {n}. Cada página tiene sus casillas seguidas.", { n: total })}
					</DialogDescription>
				</DialogHeader>
				<NumberField
					valor={pos}
					onChange={(v) => setPos(Math.max(1, Math.min(total, Math.round(v ?? 1))))}
					min={1}
					max={total}
					paso={1}
					ancho="w-full"
					ariaLabel={t("Posición")}
				/>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={close}>
						{t("Cancelar")}
					</Button>
					<Button
						size="sm"
						onClick={() => {
							if (ids) moveTo(ids, pos);
							close();
						}}
					>
						{t("Mover")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
