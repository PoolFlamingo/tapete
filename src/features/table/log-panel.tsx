import { Fragment, useMemo } from "react";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useChat } from "@/stores/chat-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { ChatPanel } from "./chat";
import { enlargeHandlers } from "./enlarge";
import { type EventCategory, eventCategory } from "./event-categories";
import { eventText, textParts } from "./event-texts";
import { formatDuration } from "./game-end-logic";
import { cardToStack, turnDuration, visibleInLog } from "./log-logic";
import { NotesPanel } from "./notes";
import { PANEL_WIDTH, type TablePanel, useScreen } from "./screen";
import { useGhostCardHover } from "./sparring/ghost-preview";
import { useMobileTable } from "./table-format";

const ICONS: Record<EventCategory, string> = {
	mover: "lucide:move",
	girar: "game-icons:clockwise-rotation",
	contadores: "game-icons:abacus",
	vida: "game-icons:hearts",
	mando: "game-icons:crown",
	biblioteca: "game-icons:card-draw",
	turno: "game-icons:hourglass",
	azar: "game-icons:rolling-dices",
	chat: "lucide:message-square",
	fin: "game-icons:checkered-flag",
	sparring: "game-icons:ghost",
	deshacer: "lucide:undo-2",
	otro: "lucide:dot",
};

const COLORS: Record<EventCategory, string> = {
	mover: "text-sky-400",
	girar: "text-violet-400",
	contadores: "text-amber-400",
	vida: "text-rose-400",
	mando: "text-orange-400",
	biblioteca: "text-emerald-400",
	turno: "text-primary",
	azar: "text-fuchsia-400",
	chat: "text-muted-foreground",
	fin: "text-primary",
	sparring: "text-purple-300",
	deshacer: "text-muted-foreground",
	otro: "text-muted-foreground",
};

/**
 * **El panel de al lado de la mesa** (H4): el registro de la partida y el
 * chat en pestañas. Se abre y se cierra con el botón de la barra; no tapa
 * los diálogos y la vista grande de las cartas se aparta de él.
 */
export function SidePanel() {
	const mobile = useMobileTable();
	const panel = useScreen((s) => s.panel);
	if (!panel) return null;
	// En el móvil no cabe al lado de la mesa: va a pantalla completa, como un diálogo.
	if (mobile) return <FullPanel panel={panel} />;
	return (
		<aside
			className="absolute top-14 right-2 bottom-2 z-[7500] flex flex-col gap-2 rounded-xl border border-white/10 bg-card p-2 shadow-2xl"
			style={{ width: PANEL_WIDTH }}
			data-tutorial="mesa-panel"
		>
			<PanelTabs panel={panel} conCerrar />
		</aside>
	);
}

/** El registro, las notas y el chat a pantalla completa (móvil). «Atrás» lo cierra como a cualquier diálogo. */
function FullPanel({ panel }: { panel: TablePanel }) {
	const { t } = useLang();
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().setPanel(null)}>
			<AdaptiveDialog
				className="flex flex-col gap-2 sm:max-w-3xl"
				cambiosSinGuardar={false}
				data-tutorial="mesa-panel"
			>
				<DialogTitle className="sr-only">{t("Registro de la partida")}</DialogTitle>
				<DialogDescription className="sr-only">
					{t("El registro, las notas y el chat de la partida.")}
				</DialogDescription>
				<PanelTabs panel={panel} conCerrar={false} />
			</AdaptiveDialog>
		</Dialog>
	);
}

function PanelTabs({ panel, conCerrar: withClose }: { panel: TablePanel; conCerrar: boolean }) {
	const { t } = useLang();
	const setPanel = useScreen((s) => s.setPanel);
	const unread = useChat((s) => s.sinLeer);
	const change = (p: string) => {
		setPanel(p as TablePanel);
		if (p === "chat") useChat.getState().marcarLeido();
	};
	return (
		<Tabs value={panel} onValueChange={change} className="flex min-h-0 flex-1 flex-col gap-2">
			<div className={cn("flex items-center gap-1.5", !withClose && "pr-10")}>
				<TabsList className="flex-1">
					<TabsTrigger value="registro">{t("Registro")}</TabsTrigger>
					<TabsTrigger value="notas">{t("Notas")}</TabsTrigger>
					<TabsTrigger value="chat">
						{t("Chat")}
						{unread > 0 && panel !== "chat" && (
							<span className="rounded-full bg-primary px-1.5 text-[10px] text-primary-foreground tabular-nums">
								{unread}
							</span>
						)}
					</TabsTrigger>
				</TabsList>
				{withClose && (
					<WithTooltip content={t("Cerrar")}>
						<Button
							size="icon-sm"
							variant="ghost"
							onClick={() => setPanel(null)}
							aria-label={t("Cerrar")}
						>
							<Icon icon="lucide:x" className="size-4" />
						</Button>
					</WithTooltip>
				)}
			</div>
			<TabsContent value="registro" className="flex min-h-0 flex-1 flex-col">
				<LogList />
			</TabsContent>
			<TabsContent value="notas" className="flex min-h-0 flex-1 flex-col">
				<NotesPanel />
			</TabsContent>
			<TabsContent value="chat" className="flex min-h-0 flex-1 flex-col">
				<ChatPanel />
			</TabsContent>
		</Tabs>
	);
}

/**
 * **El registro de la partida**: cada evento en una frase con su icono y su
 * hora, lo último arriba. Pasar el ratón por el nombre de una carta la enseña
 * en grande; «A la pila» (las últimas jugadas al campo) y «Deshacer hasta
 * aquí» (en solitario) salen al pasar por la línea.
 */
function LogList() {
	const { t, lang } = useLang();
	const log = useTable((s) => s.registro);
	const cards = useTable((s) => s.cartas);
	const players = useTable((s) => s.jugadores);
	const isSolo = useTable((s) => s.asientos.length === 1);
	const replaying = useReplay((s) => s.activa !== null);
	const timeLabel = useMemo(
		() =>
			new Intl.DateTimeFormat(localeOf(lang), {
				hour: "2-digit",
				minute: "2-digit",
				second: "2-digit",
			}),
		[lang],
	);
	const lines = useMemo(
		() =>
			log.flatMap((ev, i) => {
				if (!visibleInLog(ev)) return [];
				const ms = turnDuration(log, i);
				return [
					{
						ev,
						i,
						texto: eventText(
							ev,
							{ cartas: cards, jugadores: players },
							t,
							true,
							ms === null ? undefined : formatDuration(ms),
						),
					},
				];
			}),
		[log, cards, players, t],
	);
	return (
		<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
			<div className="flex flex-col gap-0.5 p-1 text-xs">
				{[...lines].reverse().map(({ ev, i, texto: text }) => {
					const category = eventCategory(ev);
					const icon = ICONS[category];
					const stackedCard = replaying ? null : cardToStack(log, i, cards);
					return (
						<div
							key={ev.seq}
							className="group flex items-start gap-1.5 rounded px-1.5 py-1 hover:bg-muted/60"
						>
							<Icon icon={icon} className={cn("mt-0.5 size-3.5 shrink-0", COLORS[category])} />
							<span className="min-w-0 flex-1">
								<span className="break-words">
									{textParts(text).map((p, k) =>
										typeof p === "string" ? (
											<Fragment key={k}>{p}</Fragment>
										) : "fantasma" in p ? (
											<GhostNameLink key={k} nombre={p.fantasma} />
										) : (
											<CardNameLink key={k} carta={p.carta} nombre={p.nombre} />
										),
									)}
								</span>
								<span className="block text-[10px] text-muted-foreground tabular-nums">
									{timeLabel.format(new Date(Number(ev.tMs)))}
								</span>
							</span>
							<span className="flex shrink-0 items-center gap-0.5">
								{stackedCard !== null && (
									<Button
										size="xs"
										variant="outline"
										className="opacity-0 group-hover:opacity-100 [[data-tactil]_&]:opacity-100"
										onClick={() => void perform({ que: "apilarDespues", carta: stackedCard })}
									>
										<Icon icon="lucide:layers" className="size-3" />
										{t("A la pila")}
									</Button>
								)}
								{isSolo && !replaying && ev.cambio.tipo !== "restaurar" && (
									<WithTooltip content={t("Deshacer hasta aquí")}>
										<Button
											size="icon-sm"
											variant="ghost"
											className="opacity-0 group-hover:opacity-100 [[data-tactil]_&]:opacity-100"
											onClick={() => void perform({ que: "deshacer", hasta: Number(ev.seq) })}
											aria-label={t("Deshacer hasta aquí")}
										>
											<Icon icon="lucide:undo-2" className="size-3.5" />
										</Button>
									</WithTooltip>
								)}
							</span>
						</div>
					);
				})}
				{log.length === 0 && (
					<p className="p-4 text-center text-muted-foreground">{t("Todavía no ha pasado nada.")}</p>
				)}
			</div>
		</ScrollArea>
	);
}

/** El nombre de la carta del fantasma en el registro: al pasar el ratón sale en grande. */
function GhostNameLink({ nombre: name }: { nombre: string }) {
	const hover = useGhostCardHover(name);
	return (
		<span
			className="cursor-help font-medium underline decoration-dotted underline-offset-2"
			{...hover}
		>
			{name}
		</span>
	);
}

/** El nombre de una carta en el registro: al pasar el ratón sale en grande. */
function CardNameLink({ carta: card, nombre: name }: { carta: number; nombre: string }) {
	const exists = useTable((s) => s.cartas[card] !== undefined);
	if (!exists) return <>{name}</>;
	return (
		<span
			className="cursor-help font-medium underline decoration-dotted underline-offset-2"
			{...enlargeHandlers(card)}
		>
			{name}
		</span>
	);
}
