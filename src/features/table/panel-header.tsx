import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";

/**
 * The header of a table panel (active plane, schemes): title and subtitle. On
 * mobile, where the panel covers half the battlefield, it is a button that folds
 * it to just this line (`plegado`); on desktop, plain text.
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
				collapsed ? t("Expand {panel}", { panel: title }) : t("Collapse {panel}", { panel: title })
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
