import { type ReactNode, useEffect, useRef, useState } from "react";
import { useDefaultLayout } from "react-resizable-panels";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Logo } from "@/components/logo";
import { ResizeHandle } from "@/components/resize-handle";
import { Sheet } from "@/components/sheet";
import { Button } from "@/components/ui/button";
import { Dialog, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { FriendsButton } from "@/features/friends/friends-button";
import { FriendNoticeTexts, FriendsDialog } from "@/features/friends/friends-dialog";
import { useIncomingLinks } from "@/features/friends/links";
import { useOpenPbdeck } from "@/features/library/open-pbdeck";
import { SettingsDialog } from "@/features/settings/settings-dialog";
import { TransferDialogs } from "@/features/transfer/transfer-dialogs";
import { Tutorial, useInitialTutorial } from "@/features/tutorial/tutorial";
import { registerBack, setDefaultBack } from "@/lib/back";
import { pendingItems } from "@/lib/close-guard";
import { useFormFactor } from "@/lib/form-factor";
import { hookKeyboard } from "@/lib/keyboard";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";
import { startFriends } from "@/stores/friends-store";
import { useUi, type View } from "@/stores/ui-store";
import { UpdateButton, UpdateDot, useSettingsNotice } from "./auto-update";
import { ConfirmClose } from "./confirm-close";
import { type DeckSubtab, DeckTabs, MobileBottomBar, MoreSheet } from "./mobile-bar";
import { SaveIndicator } from "./save-indicator";
import { useScrollPerView } from "./scroll-per-view";
import { backDestination, defaultBackAction } from "./shell-back";
import { useTableFullscreen } from "./table-fullscreen";
import { WindowControls } from "./window-controls";

/**
 * El marco de la app, como fabricard: barra superior y, debajo, tres paneles
 * redimensionables — la lista de cartas a la izquierda, las páginas en el
 * centro y los ajustes de exportación a la derecha. Los anchos se recuerdan.
 *
 * Una sola interfaz que cambia de disposición según el formato
 * (`lib/formato.ts`): en **escritorio** es la de siempre; en **tableta**
 * (menos de 1024 px) el mismo encabezado más compacto, Deck con dos paneles y
 * Exportar en una hoja lateral; en **móvil**, una barra de arriba con el
 * nombre del deck, una de pestañas abajo (Deck, Diseñar, Biblioteca, Buscar,
 * Jugar y Más) y Deck partido en tres pestañas (Lista, Hojas, Exportar). Con una
 * partida abierta en el móvil las dos barras se esconden y la mesa ocupa la
 * pantalla (`mesa-completa.ts`).
 */
export function AppShell({
	izquierda: leftPanel,
	centro: centered,
	derecha: rightPanel,
	biblioteca: library,
	buscar: searchRef,
	disenar: design,
	mesa: table,
}: {
	izquierda: ReactNode;
	centro: ReactNode;
	derecha: ReactNode;
	biblioteca: ReactNode;
	buscar: ReactNode;
	disenar: ReactNode;
	mesa: ReactNode;
}) {
	const lang = useLang();
	const { t } = lang;
	const { tamano: size, tactil: touch, horizontal } = useFormFactor();
	const mobile = size === "movil";
	// La disposición de tableta (encabezado compacto, dos paneles y Exportar en
	// una hoja) es para el dedo: una ventana de escritorio estrecha, con ratón,
	// sigue con los tres paneles de siempre.
	const tablet = size === "tableta" && touch;
	const view = useUi((s) => s.vista);
	const setView = useUi((s) => s.setVista);
	const [settings, setSettingsOpen] = useState(false);
	const [more, setMoreOpen] = useState(false);
	const [exportDeck, setExportOpen] = useState(false);
	const [subtab, setSubtab] = useState<DeckSubtab>("lista");
	const settingsNotice = useSettingsNotice();
	const layout = useDefaultLayout({ id: "proxybuilder.paneles", storage: localStorage });
	const tabletLayout = useDefaultLayout({
		id: "proxybuilder.paneles-tableta",
		storage: localStorage,
	});
	const tableFullscreen = useTableFullscreen();
	useInitialTutorial();
	useEffect(() => startFriends(), []);
	const mainRef = useRef<HTMLElement>(null);
	useScrollPerView(mobile && view === "deck" ? `deck:${subtab}` : view, mainRef);
	// Salir de «Diseñar» con la carta sin guardar pregunta, y se puede guardar
	// ahí mismo (como al cambiar de carta). En el móvil no se pregunta: se
	// guarda sola, como al irse a segundo plano (`lib/ciclo-de-vida.ts`).
	const [leaveDesign, setLeaveDesign] = useState<(() => void) | null>(null);
	const changeView = (v: View) => {
		if (v === view) return;
		if (view === "disenar" && useEditing.getState().pendiente) {
			if (mobile) {
				void (async () => {
					const ok = (await useEditing.getState().pendiente?.guardar()) ?? true;
					if (ok) setView(v);
				})();
				return;
			}
			setLeaveDesign(() => () => setView(v));
			return;
		}
		setView(v);
	};

	useIncomingLinks(() => changeView("mesa"));
	// Un .pbdeck que otra app abre con esta (Android).
	useOpenPbdeck();

	// El teclado de la pantalla no tapa lo que se escribe (`--alto-visible`).
	useEffect(() => (touch ? hookKeyboard() : undefined), [touch]);

	// El botón «atrás» de Android (`lib/atras.ts`). Antes de esto ya se ha
	// cerrado la capa de arriba (diálogo, hoja, menú) y lo que atiendan las
	// pantallas con sus paneles (la mesa). Aquí: desde Diseñar se vuelve a
	// Deck y, en cualquier otra, «pulsa otra vez para salir».
	const change = useRef(changeView);
	change.current = changeView;
	const texts = useRef(t);
	texts.current = t;
	useEffect(() => {
		if (!touch) return;
		const unlisten = registerBack(() => {
			const destination = backDestination(useUi.getState().vista);
			if (!destination) return false;
			change.current(destination);
			return true;
		});
		setDefaultBack(
			defaultBackAction(
				() => texts.current("Pulsa otra vez para salir"),
				() => {
					const p = pendingItems();
					return p.trabajo !== null || p.actualizando
						? texts.current("Hay un trabajo en marcha; espera a que termine.")
						: null;
				},
			),
		);
		return () => {
			unlisten();
			setDefaultBack(null);
		};
	}, [touch]);

	const screenSize = (
		<>
			<SettingsDialog open={settings} onOpenChange={setSettingsOpen} />
			<FriendsDialog />
			<FriendNoticeTexts />
			<Tutorial />
			<TransferDialogs />
			<ConfirmClose />
			<ConfirmDialog
				abierto={!!leaveDesign}
				onCerrar={() => setLeaveDesign(null)}
				titulo={t("¿Descartar los cambios?")}
				descripcion={t("Hay cambios sin guardar en esta carta.")}
				accion={t("Descartar")}
				destructiva
				onConfirmar={() => leaveDesign?.()}
				accionAlternativa={{
					texto: t("Guardar y continuar"),
					onClick: async () => {
						const ok = (await useEditing.getState().pendiente?.guardar()) ?? true;
						if (ok) leaveDesign?.();
						return ok;
					},
				}}
			/>
		</>
	);

	// Alto: en escritorio `svh`, como siempre. En táctil, el del `#root` (que ya
	// descuenta las zonas seguras) y, con el teclado abierto, hasta donde llega
	// lo que se ve (`--alto-visible`, `lib/teclado.ts`).
	const rootClasses = cn(
		"flex h-svh flex-col bg-background text-foreground",
		"[[data-tactil]_&]:h-[min(100%,calc(var(--alto-visible,100dvh)-env(safe-area-inset-top)))]",
	);

	if (mobile) {
		return (
			// `overflow-clip`: nada de lo de dentro (una barra que no cabe, una
			// rejilla) puede ensanchar el documento y crear scroll horizontal de
			// toda la pantalla. Es `clip` y no `hidden` para que no sea un
			// contenedor de scroll al que el navegador pueda mover al enfocar algo.
			<div className={cn(rootClasses, "w-full overflow-clip", horizontal && "flex-row")}>
				<div className="flex min-h-0 min-w-0 flex-1 flex-col">
					{/* Diseñar no la lleva: su propia barra dice el deck y si está guardado. */}
					{!tableFullscreen && view === "deck" && (
						// La barra de arriba del móvil (`BarraSuperior`): 3 rem, como las demás.
						<header className="flex h-12 min-w-0 shrink-0 items-center gap-1 border-b px-2">
							<Icon icon="lucide:layers" className="mx-1 size-5 shrink-0 text-primary" />
							<DeckName className="ml-0 h-10 w-auto min-w-0 flex-1 px-1.5 text-sm font-semibold dark:bg-transparent" />
							<span className="flex size-10 shrink-0 items-center justify-center">
								<SaveIndicator compacto />
							</span>
							{horizontal && <DeckTabs valor={subtab} onCambiar={setSubtab} enCabecera />}
						</header>
					)}
					<main ref={mainRef} className="min-h-0 min-w-0 flex-1">
						{view === "deck" ? (
							<div className="flex h-full min-h-0 flex-col">
								{!horizontal && <DeckTabs valor={subtab} onCambiar={setSubtab} />}
								<div className="min-h-0 flex-1">
									{subtab === "lista" ? leftPanel : subtab === "hojas" ? centered : rightPanel}
								</div>
							</div>
						) : view === "disenar" ? (
							design
						) : view === "mesa" ? (
							table
						) : view === "buscar" ? (
							searchRef
						) : (
							library
						)}
					</main>
				</div>
				{!tableFullscreen && (
					<MobileBottomBar
						vista={view}
						onCambiar={changeView}
						onMas={() => setMoreOpen(true)}
						masAbierto={more}
						lado={horizontal}
					/>
				)}
				<MoreSheet
					abierta={more}
					onCerrar={() => setMoreOpen(false)}
					onAjustes={() => setSettingsOpen(true)}
					vista={view}
				/>
				{screenSize}
			</div>
		);
	}

	return (
		<div className={rootClasses}>
			<header
				className={cn(
					"flex h-12 shrink-0 items-center gap-2.5 border-b px-3 [[data-tactil]_&]:h-14",
					tablet && "gap-1.5 px-2",
				)}
			>
				<div className="flex items-center gap-2">
					<Logo />
					<div className={cn("leading-tight", tablet && "hidden")}>
						<div className="text-sm font-semibold">Tapete</div>
						<div className="hidden text-[10px] text-muted-foreground lg:block">
							{t("Un lugar para cada jugador")}
						</div>
					</div>
				</div>
				<ToggleGroup
					type="single"
					size="sm"
					data-pestanas=""
					data-tutorial="pestanas"
					className={cn("ml-4 shrink-0", tablet && "ml-1")}
					value={view}
					onValueChange={(v) =>
						(v === "deck" ||
							v === "disenar" ||
							v === "biblioteca" ||
							v === "buscar" ||
							v === "mesa") &&
						changeView(v)
					}
				>
					<ToggleGroupItem
						value="deck"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Deck")}
					>
						<Icon icon="lucide:layers" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Deck")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="disenar"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Diseñar")}
					>
						<Icon icon="lucide:brush" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Diseñar")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="biblioteca"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Biblioteca")}
					>
						<Icon icon="lucide:book-open" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Biblioteca")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="buscar"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Buscar")}
					>
						<Icon icon="lucide:search" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Buscar")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="mesa"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Jugar")}
					>
						<Icon icon="game-icons:crossed-swords" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Jugar")}</span>
					</ToggleGroupItem>
				</ToggleGroup>
				{view !== "biblioteca" && view !== "buscar" && view !== "mesa" && <DeckName />}
				<div className={cn("ml-auto flex items-center gap-2.5", tablet && "gap-1.5")}>
					<SaveIndicator />
					<UpdateButton />
					{tablet && view === "deck" && (
						<Button
							size="sm"
							variant="outline"
							data-tutorial="exportar-boton"
							onClick={() => setExportOpen(true)}
						>
							<Icon icon="lucide:printer" className="size-4" />
							{t("Exportar")}
						</Button>
					)}
					<FriendsButton />
					<WithTooltip content={t("Tutorial de esta pantalla")}>
						<Button
							size="icon-sm"
							variant="ghost"
							data-tutorial="ayuda"
							onClick={() => useUi.getState().abrirTutorial(view)}
							aria-label={t("Tutorial de esta pantalla")}
						>
							<Icon icon="lucide:circle-help" className="size-4" />
						</Button>
					</WithTooltip>
					{/* Estrecha la ventana, solo el icono: el tooltip dice qué es. */}
					<WithTooltip content={settingsNotice ?? t("Ajustes")}>
						<Button
							size="sm"
							variant="ghost"
							data-tutorial="ajustes"
							onClick={() => setSettingsOpen(true)}
							aria-label={settingsNotice ? `${t("Ajustes")}: ${settingsNotice}` : t("Ajustes")}
							className="relative"
						>
							<Icon icon="lucide:settings" className="size-4" />
							<span className="hidden lg:inline">{t("Ajustes")}</span>
							<UpdateDot />
						</Button>
					</WithTooltip>
					{/* Solo a pantalla completa: el sistema esconde sus botones. */}
					<WindowControls />
				</div>
			</header>

			<main ref={mainRef} className="min-h-0 flex-1">
				{view === "deck" ? (
					tablet ? (
						<ResizablePanelGroup
							orientation="horizontal"
							defaultLayout={tabletLayout.defaultLayout}
							onLayoutChanged={tabletLayout.onLayoutChanged}
						>
							<ResizablePanel id="izquierda" defaultSize="38" minSize={260}>
								{leftPanel}
							</ResizablePanel>
							<ResizeHandle withHandle />
							<ResizablePanel id="centro" minSize={360}>
								{centered}
							</ResizablePanel>
						</ResizablePanelGroup>
					) : (
						<ResizablePanelGroup
							orientation="horizontal"
							defaultLayout={layout.defaultLayout}
							onLayoutChanged={layout.onLayoutChanged}
						>
							<ResizablePanel id="izquierda" defaultSize="22" minSize={260}>
								{leftPanel}
							</ResizablePanel>
							<ResizeHandle withHandle />
							<ResizablePanel id="centro" minSize={360}>
								{centered}
							</ResizablePanel>
							<ResizeHandle withHandle />
							<ResizablePanel id="derecha" defaultSize="22" minSize={260}>
								{rightPanel}
							</ResizablePanel>
						</ResizablePanelGroup>
					)
				) : view === "disenar" ? (
					design
				) : view === "mesa" ? (
					table
				) : view === "buscar" ? (
					searchRef
				) : (
					library
				)}
			</main>

			{/* Tableta: Exportar sale de un lado, con su botón de la barra. */}
			{tablet && (
				<Dialog open={exportDeck && view === "deck"} onOpenChange={setExportOpen}>
					<Sheet
						lado="derecha"
						cambiosSinGuardar={false}
						aria-describedby={undefined}
						className="gap-0 p-0 pt-[env(safe-area-inset-top)]"
					>
						<DialogTitle className="sr-only">{t("Exportar")}</DialogTitle>
						<div className="min-h-0 flex-1">{rightPanel}</div>
					</Sheet>
				</Dialog>
			)}
			{screenSize}
		</div>
	);
}

/** El nombre del deck abierto, editable en la barra (se guarda con el deck). */
function DeckName({ className }: { className?: string }) {
	const { t } = useLang();
	const saved = useDeck((s) => s.deck?.name ?? "");
	// El de fábrica, en el idioma de ahora (`lib/nombre-deck.ts`): si no se
	// toca, lo guardado no cambia.
	const name = useDeckName()(saved);
	const [text, setText] = useState(name);
	useEffect(() => setText(name), [name]);
	const confirm = () => {
		const clean = text.trim();
		if (!clean) return setText(name);
		if (clean !== name) useDeck.getState().setSinHistorial({ name: clean });
	};
	// Al irse a segundo plano (Android) el campo no pierde el foco y su texto se
	// perdería: se confirma antes de que `lib/ciclo-de-vida.ts` guarde el deck
	// (con `capture`, el primero en oír el `visibilitychange`).
	const onLeave = useRef(confirm);
	onLeave.current = confirm;
	useEffect(() => {
		const f = () => {
			if (document.visibilityState === "hidden") onLeave.current();
		};
		document.addEventListener("visibilitychange", f, { capture: true });
		return () => document.removeEventListener("visibilitychange", f, { capture: true });
	}, []);
	return (
		<Input
			value={text}
			onChange={(e) => setText(e.target.value)}
			onBlur={confirm}
			onKeyDown={(e) => {
				if (e.key === "Enter") (e.target as HTMLInputElement).blur();
				if (e.key === "Escape") setText(name);
			}}
			aria-label={t("Nombre del deck")}
			data-tutorial="nombre-deck"
			className={cn(
				"ml-2 h-7 w-64 min-w-24 shrink border-transparent bg-transparent text-sm font-medium shadow-none hover:border-input focus-visible:border-input",
				className,
			)}
		/>
	);
}
