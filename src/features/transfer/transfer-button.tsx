import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { useTransferUi } from "./store";

/** «Enviar / Recibir» en la barra de la biblioteca (en móvil, solo el icono). */
export function TransferButton() {
	const { t } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	return (
		<Button
			size={mobile ? "icon-sm" : "sm"}
			variant="outline"
			onClick={() => useTransferUi.getState().abrirPasar()}
			aria-label={t("Enviar / Recibir")}
		>
			<Icon icon="lucide:arrow-left-right" />
			{!mobile && t("Enviar / Recibir")}
		</Button>
	);
}
