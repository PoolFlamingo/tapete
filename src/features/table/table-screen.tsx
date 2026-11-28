import { useEffect, useRef, useState } from "react";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { registerBack } from "@/lib/back";
import { call } from "@/lib/ipc";
import { openDeck } from "@/stores/deck-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { Boards } from "./boards";
import { FloatingChatBubbles, useCommunicationShortcuts } from "./chat";
import { isSubscribed, leave, save, subscribe } from "./connection";
import { DamageSourcePrompt } from "./damage-source";
import { Eliminations } from "./death";
import { TableDialogs } from "./dialogs";
import { DiceLayer } from "./dice/layer";
import { hasHover } from "./enlarge";
import { TableEntry } from "./entry";
import { useExitTransition } from "./exit-transition";
import { FpsCounter, FpsWatcher } from "./fps";
import { GameOver } from "./game-over";
import { createClickAfterMenuFilter } from "./gestures";
import { LargeView } from "./large-view";
import { usePurgeLive } from "./live/ghosts";
import { SidePanel } from "./log-panel";
import { PassTurnButton, RotateNotice } from "./mobile/controls";
import { FullHand } from "./mobile/full-hand";
import { LifeScreen } from "./mobile/life-screen";
import { SeatBar } from "./mobile/seat-bar";
import { Mulligan } from "./mulligan";
import { Absentees } from "./net/absentees";
import { listenRejoin, refreshNet } from "./net/net-connection";
import { BoardSelector, ConnectionNotice } from "./net/net-status";
import { useUpToDateOriginals } from "./originals";
import { leaveReplay, ReplayBar } from "./replay";
import { Roulette } from "./roulette/roulette";
import { preloadSamples } from "./samples";
import { useScreen } from "./screen";
import { GhostPreview } from "./sparring/ghost-preview";
import { PendingReaction } from "./sparring/reaction";
import { BarTab, TableBar } from "./table-bar";
import { useMobileTable } from "./table-format";
import { TurnNotice } from "./turn";
import { useFollowTurn } from "./viewing";

/**
 * **La pestaña «Jugar»**: la entrada (elegir deck y opciones) o, con una
 * partida abierta, la mesa. Al salir de la pestaña la partida sigue abierta
 * (y se guarda); al volver, se retoma tal cual.
 */
export function TableScreen() {
	const isActive = useTable((s) => s.activa);
	const [checked, setChecked] = useState(false);
	const [deckIds, setDeckIds] = useState<string[]>([]);

	// Las muestras de sonido se cargan al abrir la pestaña, no al primer golpe.
	useEffect(() => {
		try {
			preloadSamples();
		} catch {
			// Sin dispositivo de audio no hay muestras y suena la sintetizada.
		}
	}, []);

	useEffect(() => {
		let alive = true;
		void refreshNet();
		void listenRejoin();
		call("table_state")
			.then(async (e) => {
				setDeckIds(e.deckIds);
				if (e.abierta && !useTable.getState().activa && !isSubscribed()) await subscribe();
			})
			.catch(() => {})
			.finally(() => alive && setChecked(true));
		return () => {
			alive = false;
			void save();
		};
	}, []);

	if (!checked) return null;
	return (
		<>
			{isActive ? <TableContent deckIds={deckIds} /> : <TableEntry />}
			<Roulette />
		</>
	);
}

function TableContent({ deckIds }: { deckIds: string[] }) {
	const { t } = useLang();
	const netRole = useNet((s) => s.papel);
	const replaying = useReplay((s) => s.activa !== null);
	useUpToDateOriginals();
	usePurgeLive();
	useFollowTurn();
	useCommunicationShortcuts();
	const onMobile = useMobileTable();
	const barHidden = useUi((s) => s.mesa.barraOculta);
	// Al esconderla, la barra sube y sale por arriba mientras baja la pestaña; al sacarla, al revés.
	const bar = useExitTransition(!barHidden);
	const tab = useExitTransition(barHidden);
	const [askLeave, setAskLeave] = useState(false);
	const [askRestart, setAskRestart] = useState(false);
	const [askEdit, setAskEdit] = useState(false);
	// Siendo anfitrión: si al salir la partida sigue con otro jugador.
	const [canHandOver, setCanHandOver] = useState(false);
	// Los decks de la partida, por asiento (el estado se leyó antes de empezar y puede venir vacío).
	const [ids, setIds] = useState(deckIds);
	useEffect(() => {
		if (deckIds.length > 0) return setIds(deckIds);
		void call("table_state").then((e) => setIds(e.deckIds));
	}, [deckIds]);
	// El deck de quien juega ahora (para editarlo y para su tapete).
	const seats = useTable((s) => s.asientos);
	const realMe = useTable((s) => s.yo);
	// En red solo se sabe el propio (el de los demás llega vacío): el de mi asiento.
	const deckId2 = ids[Math.max(0, seats.indexOf(realMe ?? -1))] || ids[0] || null;

	// El botón «atrás» de Android: lo de arriba (diálogos, menús, la mano, la vida, el
	// registro) lo cierra `lib/atras.ts` solo, por ser capas de Radix; antes de salir se
	// quita lo que se está leyendo o eligiendo, y por fin se pregunta si salir de la
	// partida (queda guardada), como el botón de la barra.
	const leaveOnBack = () => {
		if (replaying) return void leaveReplay();
		if (netRole === "anfitrion") {
			call("net_state")
				.then((e) => setCanHandOver(e.puedeCeder))
				.catch(() => setCanHandOver(false));
		}
		setAskLeave(true);
	};
	const leaveRef = useRef(leaveOnBack);
	leaveRef.current = leaveOnBack;
	useEffect(
		() =>
			registerBack(() => {
				const m = useTable.getState();
				if (m.sobre !== null) {
					m.setSobre(null);
					return true;
				}
				const p = useScreen.getState();
				if (p.fantasma !== null) {
					p.setFantasma(null);
					return true;
				}
				if (p.modo) {
					p.setModo(null);
					return true;
				}
				leaveRef.current();
				return true;
			}),
		[],
	);

	// Mantener el dedo sobre algo que también hace algo al tocarlo abre su menú; el clic que
	// llega al soltar no se quiere (robaría una carta, cambiaría de tablero…).
	useEffect(() => {
		const filter = createClickAfterMenuFilter();
		// Con el ratón no hay clic tras el clic derecho: solo se filtra lo del dedo.
		let byTouch = false;
		const handleMenu = () => {
			if (!byTouch) return;
			filter.menu();
			// La carta que se leía en grande taparía el menú.
			useTable.getState().setSobre(null);
			useScreen.getState().setFantasma(null);
		};
		const onDown = (e: PointerEvent) => {
			byTouch = !hasHover(e.pointerType);
			filter.bajar();
		};
		const handleClick = (e: MouseEvent) => {
			if (!filter.clic()) return;
			e.stopPropagation();
			e.preventDefault();
		};
		// táctil: solo se oye cuándo sale un menú (clic derecho o pulsación larga) para descartar el clic de al soltar.
		window.addEventListener("contextmenu", handleMenu, true);
		window.addEventListener("pointerdown", onDown, true);
		window.addEventListener("click", handleClick, true);
		return () => {
			window.removeEventListener("contextmenu", handleMenu, true);
			window.removeEventListener("pointerdown", onDown, true);
			window.removeEventListener("click", handleClick, true);
		};
	}, []);

	const editDeck = async () => {
		if (!deckId2) return;
		await save();
		await openDeck(deckId2);
		useUi.getState().setVista("deck");
	};

	return (
		<div className="relative isolate size-full overflow-hidden bg-black">
			<Boards deckIds={ids} />
			{replaying ? (
				<ReplayBar />
			) : (
				<>
					{bar.montado && (
						<TableBar
							className={topAnimation(bar)}
							onSalir={() => {
								if (netRole === "anfitrion") {
									call("net_state")
										.then((e) => setCanHandOver(e.puedeCeder))
										.catch(() => setCanHandOver(false));
								}
								setAskLeave(true);
							}}
							onEditarDeck={() => setAskEdit(true)}
							onReiniciar={() => setAskRestart(true)}
						/>
					)}
					{tab.montado && <BarTab className={topAnimation(tab)} />}
				</>
			)}
			<BoardSelector />
			{onMobile && !replaying && (
				<>
					<SeatBar />
					<PassTurnButton />
					<FullHand />
					<LifeScreen />
				</>
			)}
			{onMobile && <RotateNotice />}
			<ConnectionNotice />
			{!replaying && <Absentees />}
			<DiceLayer />
			{!replaying && <PendingReaction />}
			<FloatingChatBubbles />
			<SidePanel />
			<LargeView />
			<GhostPreview />
			{!replaying && (
				<>
					<TurnNotice />
					<Mulligan />
					<DamageSourcePrompt />
					<Eliminations />
					<GameOver />
				</>
			)}
			<TableDialogs deckId={deckId2} />
			<FpsCounter />
			<FpsWatcher />
			{netRole ? (
				<ConfirmDialog
					abierto={askLeave}
					onCerrar={() => setAskLeave(false)}
					titulo={t("¿Salir de la partida?")}
					descripcion={
						netRole === "anfitrion"
							? canHandOver
								? t("Eres el anfitrión: la partida sigue con otro jugador.")
								: t("Eres el anfitrión: la partida se cierra para todos.")
							: t("Los demás siguen jugando sin ti.")
					}
					accion={t("Salir")}
					destructiva
					onConfirmar={() => void leave(false)}
				/>
			) : (
				<ConfirmDialog
					abierto={askLeave}
					onCerrar={() => setAskLeave(false)}
					titulo={t("¿Salir de la mesa?")}
					descripcion={t("Puedes dejar la partida guardada para seguirla luego o terminarla.")}
					accion={t("Terminarla")}
					destructiva
					onConfirmar={() => void leave(false)}
					accionAlternativa={{
						texto: t("Dejarla para luego"),
						onClick: async () => {
							await leave(true);
							return true;
						},
					}}
				/>
			)}
			<ConfirmDialog
				abierto={askRestart}
				onCerrar={() => setAskRestart(false)}
				titulo={t("¿Empezar otra partida?")}
				descripcion={t("Con el mismo deck y una mano nueva. La partida de ahora se pierde.")}
				accion={t("Otra partida")}
				onConfirmar={() => void perform({ que: "reiniciar" })}
			/>
			<ConfirmDialog
				abierto={askEdit}
				onCerrar={() => setAskEdit(false)}
				titulo={t("¿Editar este deck?")}
				descripcion={t("La partida se queda guardada: la sigues al volver a «Jugar».")}
				accion={t("Editar el deck")}
				onConfirmar={() => void editDeck()}
			/>
		</div>
	);
}

/** Entrar bajando desde arriba y salir subiendo, para la barra y su pestaña. */
function topAnimation(e: ReturnType<typeof useExitTransition>): string {
	if (e.saliendo) {
		return "pointer-events-none animate-out fade-out slide-out-to-top-[150%] fill-mode-forwards duration-200";
	}
	return e.animar ? "animate-in fade-in slide-in-from-top-[150%] duration-200" : "";
}
