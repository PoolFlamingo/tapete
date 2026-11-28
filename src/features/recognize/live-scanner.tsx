/**
 * **The live scanner** (Android), like ManaBox: the camera full screen, a guide frame and the
 * outline of the card Rust sees; each new card goes into the tray without pressing anything
 * (`recognize::live`).
 *
 * Kotlin puts the camera BEHIND the web view (`EscanerCartas.kt`), so while it is open
 * `html[data-escaner]` makes `html` and `body` transparent and hides the app (`#root`, without
 * unmounting it: `index.css`). This goes in a portal outside `#root`; dialogs (a card's details)
 * come out on top.
 */
import { Channel } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Point } from "@/bindings/Point";
import type { ScannerState } from "@/bindings/ScannerState";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TopBar } from "@/components/top-bar";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { registerBack } from "@/lib/back";
import { call } from "@/lib/ipc";
import { openCameraSettings } from "@/lib/scanner";
import { useRecognize } from "@/stores/recognize-store";
import { addToDeck } from "./add-recognized";
import { total } from "./logic";
import { choosePhotos } from "./recognize-dialog";
import { Tray } from "./tray";
import { fitCorners, guideFrame } from "./viewfinder";

export function LiveScanner() {
	const alive = useRecognize((s) => s.vivo);
	if (!alive) return null;
	return createPortal(<Content />, document.body);
}

type ViewingState = Extract<ScannerState, { tipo: "viendo" }>;

/**
 * Leaves the scanner: with something in the tray, to the dialog (it is not lost); otherwise,
 * closes.
 */
function closeScanner() {
	const s = useRecognize.getState();
	if (s.items.length > 0) s.verVivo(false);
	else s.cerrar();
}

function Content() {
	const { t, mensaje: message } = useLang();
	const items = useRecognize((s) => s.items);
	const mode = useRecognize((s) => s.modo);
	const [isOpen, setIsOpen] = useState(false);
	const [error, setError] = useState<unknown>(null);
	const [viewing, setViewing] = useState<ViewingState | null>(null);
	const [torch, setTorch] = useState(false);
	const [latest, setLatest] = useState<string | null>(null);
	const [notice, setNotice] = useState<string | null>(null);
	const [adding, setAdding] = useState(false);
	const [screenSize, setScreenSize] = useState({ w: window.innerWidth, h: window.innerHeight });
	const messageRef = useRef(message);
	messageRef.current = message;

	// The camera: opened on mount and closed on unmount.
	useEffect(() => {
		const html = document.documentElement;
		html.dataset.escaner = "";
		let alive = true;
		const channel = new Channel<ScannerState>();
		channel.onmessage = (m) => {
			if (!alive) return;
			if (m.tipo === "viendo") {
				setViewing(m);
			} else if (m.tipo === "reconocida") {
				useRecognize.getState().recibir(m.reconocida);
				const c = m.reconocida.impresiones.find((i) => i.carta.id === m.reconocida.mejor)?.carta;
				setLatest(c ? (c.printedName ?? c.name) : null);
				setNotice(null);
				try {
					navigator.vibrate?.(40);
				} catch {
					// No vibration.
				}
			} else {
				setNotice(messageRef.current(m.error));
			}
		};
		call("recognize_live_open", { channel: channel })
			.then(() => alive && setIsOpen(true))
			.catch((e) => alive && setError(e));
		return () => {
			alive = false;
			delete html.dataset.escaner;
			void call("recognize_live_close", {}).catch(() => {});
		};
	}, []);

	// Android's “back” leaves the scanner.
	useEffect(
		() =>
			registerBack(() => {
				closeScanner();
				return true;
			}),
		[],
	);

	useEffect(() => {
		const measure = () => setScreenSize({ w: window.innerWidth, h: window.innerHeight });
		window.addEventListener("resize", measure);
		return () => window.removeEventListener("resize", measure);
	}, []);

	// The last-card notice goes away on its own.
	useEffect(() => {
		if (!latest) return;
		const id = setTimeout(() => setLatest(null), 2500);
		return () => clearTimeout(id);
	}, [latest]);

	const toggleTorch = async () => {
		try {
			setTorch(await call("recognize_live_torch", { enabled: !torch }));
		} catch (e) {
			setNotice(message(e));
		}
	};

	const addCards = async () => {
		setAdding(true);
		try {
			if ((await addToDeck(useRecognize.getState().items, mode, t)) > 0) {
				useRecognize.getState().cerrar();
			}
		} catch (e) {
			setNotice(message(e));
		} finally {
			setAdding(false);
		}
	};

	const n = total(items);
	const state = error
		? null
		: !isOpen
			? t("Opening the camera…")
			: latest
				? t("Recognised: {carta}", { carta: latest })
				: viewing?.leyendo
					? t("Reading…")
					: viewing?.esquinas
						? t("Hold still a moment…")
						: t("Point at a card, straight on and in good light.");

	return (
		<div
			className="fixed inset-0 z-40 flex flex-col text-foreground select-none"
			data-escaner-vista=""
		>
			<TopBar
				titulo={t("Scan cards")}
				inicio={
					<WithTooltip content={t("Close")}>
						<Button size="icon-sm" variant="ghost" aria-label={t("Close")} onClick={closeScanner}>
							<Icon icon="lucide:x" />
						</Button>
					</WithTooltip>
				}
			>
				<WithTooltip content={torch ? t("Turn off the flashlight") : t("Turn on the flashlight")}>
					<Button
						size="icon-sm"
						variant={torch ? "default" : "ghost"}
						aria-label={torch ? t("Turn off the flashlight") : t("Turn on the flashlight")}
						onClick={() => void toggleTorch()}
						disabled={!isOpen}
					>
						<Icon icon={torch ? "lucide:flashlight-off" : "lucide:flashlight"} />
					</Button>
				</WithTooltip>
				<WithTooltip content={t("Choose from gallery")}>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Choose from gallery")}
						onClick={() => void choosePhotos(t("Images")).catch((e) => setNotice(message(e)))}
					>
						<Icon icon="lucide:images" />
					</Button>
				</WithTooltip>
			</TopBar>

			<div className="flex min-h-0 flex-1 flex-col landscape:flex-row">
				<div className="relative min-h-0 flex-1">
					{error ? (
						<NoCamera error={error} />
					) : (
						<Viewfinder viendo={viewing} pantalla={screenSize} />
					)}
					{state && (
						<p className="absolute inset-x-0 bottom-3 mx-auto w-fit max-w-[90%] rounded-full bg-black/60 px-3 py-1.5 text-center text-xs text-white">
							{state}
						</p>
					)}
					{notice && (
						<p className="absolute inset-x-0 top-3 mx-auto w-fit max-w-[90%] rounded-lg bg-destructive px-3 py-1.5 text-center text-xs text-white">
							{notice}
						</p>
					)}
				</div>
				{items.length > 0 && (
					<div className="flex max-h-[40%] shrink-0 flex-col border-t bg-background/95 landscape:max-h-none landscape:w-80 landscape:border-t-0 landscape:border-l">
						<ScrollArea className="min-h-0 flex-1">
							<Tray items={[...items].reverse()} compacta />
						</ScrollArea>
						<div className="flex shrink-0 items-center gap-2 border-t p-2">
							<span className="mr-auto truncate text-xs text-muted-foreground">
								{t("{n} cards recognised", { n })}
							</span>
							{mode.tipo === "deck" && (
								<Button size="sm" onClick={() => void addCards()} disabled={n === 0 || adding}>
									{adding ? (
										<Icon icon="lucide:loader-2" className="animate-spin" />
									) : (
										<Icon icon="lucide:plus" />
									)}
									{t("Add to the deck")}
								</Button>
							)}
						</div>
					</div>
				)}
			</div>
		</div>
	);
}

/** The guide frame and the card outline, over the camera. */
function Viewfinder({
	viendo: viewing,
	pantalla: screenSize,
}: {
	viendo: ViewingState | null;
	pantalla: { w: number; h: number };
}) {
	const [boxSize, setBoxSize] = useState<{ w: number; h: number } | null>(null);
	const ref = useRef<HTMLDivElement>(null);
	// Measured again on rotating the screen (`pantalla` changes).
	useEffect(() => {
		const el = ref.current;
		if (el) setBoxSize({ w: el.clientWidth, h: el.clientHeight });
	}, [screenSize]);
	const guide = boxSize ? guideFrame(boxSize.w, boxSize.h) : null;
	const outline =
		boxSize && viewing?.esquinas
			? fitCorners(
					viewing.esquinas,
					viewing.ancho,
					viewing.alto,
					screenSize,
					ref.current?.getBoundingClientRect(),
				)
			: null;
	return (
		<div ref={ref} className="absolute inset-0">
			{boxSize && (
				<svg
					className="absolute inset-0 size-full"
					viewBox={`0 0 ${boxSize.w} ${boxSize.h}`}
					aria-hidden
				>
					{guide && (
						<rect
							x={guide.x}
							y={guide.y}
							width={guide.w}
							height={guide.h}
							rx={guide.w * 0.05}
							fill="none"
							stroke="white"
							strokeOpacity={0.7}
							strokeWidth={2}
							strokeDasharray="10 8"
						/>
					)}
					{outline && (
						<polygon
							points={outline.map((p: Point) => `${p.x},${p.y}`).join(" ")}
							fill="none"
							stroke={viewing?.leyendo ? "#f59e0b" : "var(--primary)"}
							strokeWidth={3}
							strokeLinejoin="round"
						/>
					)}
				</svg>
			)}
		</div>
	);
}

/** No camera or no permission: it says so and lets you go to the settings or the gallery. */
function NoCamera({ error }: { error: unknown }) {
	const { t, mensaje: message } = useLang();
	const noPermission =
		(error as { params?: { motivo?: string } })?.params?.motivo === "permiso_camara";
	return (
		<div className="flex h-full flex-col items-center justify-center gap-2.5 bg-background p-4 text-center">
			<Icon icon="lucide:camera-off" className="size-8 text-muted-foreground" />
			<p className="max-w-80 text-xs">{message(error)}</p>
			<div className="flex flex-wrap justify-center gap-1.5">
				{noPermission && (
					<Button size="sm" onClick={() => void openCameraSettings()}>
						<Icon icon="lucide:settings" />
						{t("Open settings")}
					</Button>
				)}
				<Button size="sm" variant="outline" onClick={() => void choosePhotos(t("Images"))}>
					<Icon icon="lucide:images" />
					{t("Choose from gallery")}
				</Button>
			</div>
		</div>
	);
}
