/**
 * El botón «Identificar por foto» (Buscar y «Añadir carta»): en el móvil abre
 * el escáner en vivo; en el escritorio, el diálogo para soltar o elegir fotos.
 */
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useIsMobile } from "@/lib/platform";
import { type RecognizeMode, useRecognize } from "@/stores/recognize-store";

export function RecognizeButton({
	modo: mode,
	antes: before,
	conTexto: withText = false,
}: {
	modo: RecognizeMode;
	/** Lo que hay que hacer antes de abrir (cerrar «Añadir carta»). */
	antes?: () => void;
	/** Con el texto al lado (si no, solo el icono con su ayuda). */
	conTexto?: boolean;
}) {
	const { t } = useLang();
	const mobile = useIsMobile();
	const open = () => {
		before?.();
		useRecognize.getState().abrir(mode, mobile);
	};
	return (
		<WithTooltip content={t("Identify from a photo")}>
			<Button
				size="sm"
				variant="outline"
				aria-label={t("Identify from a photo")}
				data-tutorial="identificar-foto"
				onClick={open}
			>
				<Icon icon="lucide:scan-line" />
				{withText && <span className="max-sm:sr-only">{t("From photo")}</span>}
			</Button>
		</WithTooltip>
	);
}
