import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { saveNow, useDeck } from "@/stores/deck-store";

/**
 * “Saved / Saving… / Unsaved / Error saving”, in the top bar. `compacto` (mobile): only the icon;
 * the text is left for the screen reader.
 */
export function SaveIndicator({ compacto: compact = false }: { compacto?: boolean }) {
	const { t, mensaje: message } = useLang();
	const saved = useDeck((s) => s.guardado);
	const error = useDeck((s) => s.errorGuardado);
	const name = useDeck((s) => s.deck?.name);
	if (!name) return null;

	const content = {
		saved: (
			<>
				<Icon icon="lucide:check" className="size-3.5 text-primary" />
				<IndicatorText compacto={compact}>{t("Saved")}</IndicatorText>
			</>
		),
		saving: (
			<>
				<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
				<IndicatorText compacto={compact}>{t("Saving…")}</IndicatorText>
			</>
		),
		dirty: compact ? (
			<>
				<Icon icon="lucide:circle-dot" className="size-3.5" />
				<IndicatorText compacto>{t("Unsaved")}</IndicatorText>
			</>
		) : (
			t("Unsaved")
		),
		error: (
			<>
				<Icon icon="lucide:alert-triangle" className="size-3.5 text-destructive" />
				<IndicatorText compacto={compact}>{t("Couldn't save")}</IndicatorText>
			</>
		),
	}[saved];

	const label = (
		<span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">{content}</span>
	);
	// With an error, it can be retried right there (the tooltip says what happened).
	return saved === "error" ? (
		<WithTooltip content={`${message(error)} ${t("Click to retry.")}`}>
			<Button
				size="xs"
				variant="ghost"
				className="text-[11px] text-muted-foreground"
				// touch: no tooltip; tapping it retries and the reason appears in a notice (`toast.error`)
				onClick={() =>
					void saveNow().catch((e) => {
						toast.error(message(e));
					})
				}
			>
				{content}
			</Button>
		</WithTooltip>
	) : (
		label
	);
}

function IndicatorText({ compacto: compact, children }: { compacto: boolean; children: string }) {
	return compact ? <span className="sr-only">{children}</span> : children;
}
