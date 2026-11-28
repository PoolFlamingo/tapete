import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";

/**
 * La cabecera de un panel de la mesa (plano activo, planes): título y subtítulo.
 * En el móvil, donde el panel tapa medio campo, es un botón que lo pliega a
 * solo esta línea (`plegado`); en escritorio, texto sin más.
 */
export function PanelHeader({
	titulo: title,
	subtitulo: subtitle,
	plegable: collapsible,
	plegado: collapsed,
	onPlegar: onCollapse,
}: {
	titulo: string;
	subtitulo: string;
	plegable: boolean;
	plegado: boolean;
	onPlegar: (on: boolean) => void;
}) {
	const { t } = useLang();
	const text = (
		<span className="flex min-w-0 flex-1 flex-col text-left text-[10px] leading-tight">
			<span className="font-semibold tracking-wider uppercase">{title}</span>
			<span className="text-white/60">{subtitle}</span>
		</span>
	);
	if (!collapsible) return <div className="flex">{text}</div>;
	return (
		<button
			type="button"
			aria-expanded={!collapsed}
			aria-label={
				collapsed ? t("Desplegar {panel}", { panel: title }) : t("Plegar {panel}", { panel: title })
			}
			onClick={() => onCollapse(!collapsed)}
			className="flex min-h-8 items-center gap-1.5"
		>
			{text}
			<Icon
				icon={collapsed ? "lucide:chevron-down" : "lucide:chevron-up"}
				className="size-4 shrink-0"
			/>
		</button>
	);
}
