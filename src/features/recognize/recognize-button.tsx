/**
 * The “Identify by photo” button (Search and “Add card”): on mobile it opens the live scanner; on
 * desktop, the dialog to drop or choose photos.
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
	/** What has to be done before opening (closing “Add card”). */
	antes?: () => void;
	/** With the text next to it (otherwise, only the icon with its help). */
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
