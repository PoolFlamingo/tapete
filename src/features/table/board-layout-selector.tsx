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

/** La disposición que vale ahora y cómo cambiarla (se recuerda por número de jugadores). */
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
	// En el móvil, un tablero a la vez siempre; lo recordado es de escritorio y tableta.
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
 * **Cómo se reparten los tableros** de la mesa (un menú en la barra): un
 * tablero, dos lado a lado, uno grande con miniaturas, todos iguales o por
 * equipos. Con un solo jugador no aparece.
 */
export function BoardLayoutSelector({ className }: { className?: string }) {
	const { t } = useLang();
	const { n, conEquipos: withTeams, config, cambiar: change } = useBoardLayout();
	if (n < 2) return null;
	const label: Record<BoardLayoutMode, string> = {
		unico: t("Un solo tablero"),
		dividido: t("Dos tableros"),
		foco: t("Uno grande y los demás en miniatura"),
		rejilla: t("Todos iguales"),
		equipos: t("Por equipos"),
		movil: t("Un solo tablero"),
	};
	const icon = ICONS[config.modo];
	return (
		<DropdownMenu>
			<WithTooltip content={t("Disposición de los tableros")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Disposición de los tableros")}
						className={className}
					>
						<Icon icon={icon} className="size-4" />
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="center" className="z-[9000] w-72">
				<DropdownMenuLabel>{t("Disposición de los tableros")}</DropdownMenuLabel>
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
						<DropdownMenuLabel>{t("Tira de miniaturas")}</DropdownMenuLabel>
						<DropdownMenuRadioGroup
							value={config.tira}
							onValueChange={(v) => change({ tira: v as StripSide })}
						>
							<DropdownMenuRadioItem value="arriba">{t("Arriba")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="derecha">{t("A la derecha")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="abajo">{t("Abajo")}</DropdownMenuRadioItem>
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
							<DropdownMenuRadioItem value="lado">
								{t("Uno al lado del otro")}
							</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="encima">
								{t("Uno encima del otro")}
							</DropdownMenuRadioItem>
						</DropdownMenuRadioGroup>
					</>
				)}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
