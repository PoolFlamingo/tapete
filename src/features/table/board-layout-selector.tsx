import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuLabel,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import {
	type BoardLayoutConfig,
	type BoardLayoutMode,
	boardLayoutFor,
	boardLayoutKey,
	MOBILE_BOARD_LAYOUT,
	modesFor,
	type StripSide,
} from "./board-layout";
import { useMobileTable } from "./table-format";

const ICONS: Record<BoardLayoutMode, string> = {
	unico: "lucide:square",
	dividido: "lucide:rows-2",
	foco: "lucide:panel-bottom",
	rejilla: "lucide:layout-grid",
	equipos: "lucide:users",
	movil: "lucide:smartphone",
};

/** The board layout that applies now and how to change it (remembered per number of players). */
export function useBoardLayout(): {
	n: number;
	conEquipos: boolean;
	config: BoardLayoutConfig;
	cambiar: (c: Partial<BoardLayoutConfig>) => void;
} {
	const mobile = useMobileTable();
	const n = useTable((s) => s.asientos.length);
	const saved = useUi((s) => s.mesa.disposicion);
	const withTeams = useTable((s) => (s.general?.equipos.length ?? 0) > 0);
	const spectator = useNet((s) => s.papel === "espectador");
	// On mobile, always one board at a time; what is remembered is for desktop and tablet.
	const config = mobile ? MOBILE_BOARD_LAYOUT : boardLayoutFor(saved, n, withTeams, spectator);
	const change = (c: Partial<BoardLayoutConfig>) =>
		useUi.getState().setMesa({
			disposicion: {
				...useUi.getState().mesa.disposicion,
				[boardLayoutKey(n, spectator)]: { ...config, ...c },
			},
		});
	return { n, conEquipos: withTeams, config, cambiar: change };
}

/**
 * **How the table's boards are arranged** (a menu in the bar): a single board,
 * two side by side, one big with miniatures, all the same size or by teams.
 * With a single player it does not appear.
 */
export function BoardLayoutSelector({ className }: { className?: string }) {
	const { t } = useLang();
	const { n, conEquipos: withTeams, config, cambiar: change } = useBoardLayout();
	if (n < 2) return null;
	const label: Record<BoardLayoutMode, string> = {
		unico: t("A single board"),
		dividido: t("Two boards"),
		foco: t("One large, the rest as thumbnails"),
		rejilla: t("All the same size"),
		equipos: t("By teams"),
		movil: t("A single board"),
	};
	const icon = ICONS[config.modo];
	return (
		<DropdownMenu>
			<WithTooltip content={t("Board layout")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Board layout")}
						className={className}
					>
						<Icon icon={icon} className="size-4" />
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="center" className="z-[9000] w-72">
				<DropdownMenuLabel>{t("Board layout")}</DropdownMenuLabel>
				<DropdownMenuRadioGroup
					value={config.modo}
					onValueChange={(v) => change({ modo: v as BoardLayoutMode })}
				>
					{modesFor(n, withTeams).map((m) => (
						<DropdownMenuRadioItem key={m} value={m}>
							{label[m]}
						</DropdownMenuRadioItem>
					))}
				</DropdownMenuRadioGroup>
				{config.modo === "foco" && (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuLabel>{t("Thumbnail strip")}</DropdownMenuLabel>
						<DropdownMenuRadioGroup
							value={config.tira}
							onValueChange={(v) => change({ tira: v as StripSide })}
						>
							<DropdownMenuRadioItem value="arriba">{t("Top")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="derecha">{t("On the right")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="abajo">{t("Bottom")}</DropdownMenuRadioItem>
						</DropdownMenuRadioGroup>
					</>
				)}
				{config.modo === "dividido" && (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuRadioGroup
							value={config.vertical ? "lado" : "encima"}
							onValueChange={(v) => change({ vertical: v === "lado" })}
						>
							<DropdownMenuRadioItem value="lado">{t("Side by side")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="encima">
								{t("One above the other")}
							</DropdownMenuRadioItem>
						</DropdownMenuRadioGroup>
					</>
				)}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
