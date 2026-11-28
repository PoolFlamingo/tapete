import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { saveNow, useDeck } from "@/stores/deck-store";

/**
 * «Guardado / Guardando… / Sin guardar / Error al guardar», en la barra superior.
 * `compacto` (móvil): solo el icono; el texto queda para el lector de pantalla.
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
				<IndicatorText compacto={compact}>{t("Guardado")}</IndicatorText>
			</>
		),
		saving: (
			<>
				<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
				<IndicatorText compacto={compact}>{t("Guardando…")}</IndicatorText>
			</>
		),
		dirty: compact ? (
			<>
				<Icon icon="lucide:circle-dot" className="size-3.5" />
				<IndicatorText compacto>{t("Sin guardar")}</IndicatorText>
			</>
		) : (
			t("Sin guardar")
		),
		error: (
			<>
				<Icon icon="lucide:alert-triangle" className="size-3.5 text-destructive" />
				<IndicatorText compacto={compact}>{t("Error al guardar")}</IndicatorText>
			</>
		),
	}[saved];

	const label = (
		<span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">{content}</span>
	);
	// Con error, se puede volver a intentar ahí mismo (el tooltip dice qué pasó).
	return saved === "error" ? (
		<WithTooltip content={`${message(error)} ${t("Pulsa para reintentar.")}`}>
			<Button
				size="xs"
				variant="ghost"
				className="text-[11px] text-muted-foreground"
				// táctil: sin tooltip, al tocarlo se reintenta y el motivo sale en un aviso (`toast.error`)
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
