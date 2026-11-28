import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { Playmat } from "@/bindings/Playmat";
import type { PlaymatSource } from "@/bindings/PlaymatSource";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SliderRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { openForImport } from "@/lib/dialogs";
import { artUrl, searchUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useScreen } from "./screen";

/**
 * **El tapete de un deck**: una imagen del equipo o la ilustración de una
 * carta de Scryfall, con un velo para que se lean las cartas. Gratis y del
 * usuario (va al almacén de imágenes). Sin tapete propio, sale el general.
 */
export function PlaymatDialog({
	abierto: isOpen,
	onCerrar: onClose,
	deckId,
	enPartida: inGame = false,
}: {
	abierto: boolean;
	onCerrar: () => void;
	deckId: string | null;
	/** Con la partida abierta, el tapete nuevo se lleva a ella para que lo vean
	 *  los demás (`table_playmat_in_game`: si el del deck que juego no cambió, nada). */
	enPartida?: boolean;
}) {
	const { t, mensaje: errorMessage } = useLang();
	const [general, setGeneral] = useState(false);
	const deck = general ? null : deckId;
	const [playmat, setPlaymat] = useState<Playmat | null>(null);
	const [veil, setVeil] = useState(40);
	const [blur, setBlur] = useState(0);
	const [q, setQ] = useState("");
	const [results, setResults] = useState<CardSummary[]>([]);
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		if (!isOpen) return;
		call("table_playmat_get", { deck })
			.then((mat) => {
				setPlaymat(mat);
				if (mat) {
					setVeil(mat.velo);
					setBlur(mat.desenfoque);
				}
			})
			.catch(() => setPlaymat(null));
	}, [isOpen, deck]);

	const put = async (origin: PlaymatSource | null) => {
		setBusy(true);
		try {
			setPlaymat(await call("table_playmat_set", { deck, origin: origin, veil: veil, blur: blur }));
			useScreen.getState().avisarTapete();
			if (inGame && deckId) await call("table_playmat_in_game", { deck: deckId });
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setBusy(false);
		}
	};

	const fromFile = async () => {
		const paths = await openForImport({
			multiple: false,
			filters: [{ name: t("Imágenes"), extensions: ["png", "jpg", "jpeg", "webp"] }],
		});
		if (paths?.[0]) await put({ tipo: "fichero", ruta: paths[0] });
	};

	const search = async () => {
		if (!q.trim()) return;
		setBusy(true);
		try {
			setResults(await call("card_search", { q: q.trim(), lang: null, highresOnly: false }));
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setBusy(false);
		}
	};

	const settings = (v: number, d: number) => {
		if (playmat)
			void call("table_playmat_settings", { deck, veil: v, blur: d })
				.then(() => useScreen.getState().avisarTapete())
				.catch(() => {});
	};

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-2xl" cambiosSinGuardar={false} ocupado={busy}>
				<DialogHeader>
					<DialogTitle>{t("Tapete")}</DialogTitle>
					<DialogDescription>
						{t(
							"El fondo de tu lado de la mesa. Los demás jugadores lo verán tal cual en las partidas en línea.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5">
					<label className="flex items-center gap-2.5 text-xs">
						<Switch checked={general} onCheckedChange={setGeneral} />
						{t("El general (para los decks sin tapete propio)")}
					</label>
					<div className="relative aspect-[16/7] overflow-hidden rounded-lg border bg-muted">
						{playmat ? (
							<>
								<img
									src={artUrl(playmat.blob, 1000)}
									alt=""
									className="size-full object-cover"
									style={{ filter: `blur(${blur / 2}px)` }}
								/>
								<div className="absolute inset-0 bg-black" style={{ opacity: veil / 100 }} />
							</>
						) : (
							<div className="flex size-full items-center justify-center text-xs text-muted-foreground">
								{t("Sin tapete: el fondo del tema.")}
							</div>
						)}
					</div>
					<div className="grid grid-cols-2 gap-2.5">
						<SliderRow
							etiqueta={t("Velo")}
							valor={veil}
							onChange={setVeil}
							onSoltar={(v) => settings(v, blur)}
							min={0}
							max={90}
							sufijo=" %"
						/>
						<SliderRow
							etiqueta={t("Desenfoque")}
							valor={blur}
							onChange={setBlur}
							onSoltar={(d) => settings(veil, d)}
							min={0}
							max={20}
							sufijo=" px"
						/>
					</div>
					<div className="flex gap-2.5">
						<Button size="sm" variant="outline" onClick={() => void fromFile()} disabled={busy}>
							<Icon icon="lucide:folder-open" className="size-3.5" />
							{t("Imagen del equipo…")}
						</Button>
						<Button
							size="sm"
							variant="ghost"
							onClick={() => void put(null)}
							disabled={busy || !playmat}
						>
							<Icon icon="lucide:trash-2" className="size-3.5" />
							{t("Quitar")}
						</Button>
					</div>
					<div className="flex gap-2.5" data-filtro="">
						<Input
							value={q}
							onChange={(e) => setQ(e.target.value)}
							onKeyDown={(e) => e.key === "Enter" && void search()}
							placeholder={t("Ilustración de una carta de Scryfall…")}
							className="h-7 text-xs"
						/>
						<Button size="sm" onClick={() => void search()} disabled={busy}>
							{busy ? (
								<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
							) : (
								<Icon icon="lucide:search" className="size-3.5" />
							)}
							{t("Buscar")}
						</Button>
					</div>
					{results.length > 0 && (
						<ScrollArea className="h-56">
							<div className="grid grid-cols-6 gap-2.5 p-1">
								{results.map((r) => (
									<button
										key={r.id}
										type="button"
										disabled={busy}
										onClick={() => void put({ tipo: "scryfall", scryfallId: r.id })}
										className="overflow-hidden rounded-md border hover:ring-2 hover:ring-primary"
									>
										{r.thumb && <img src={searchUrl(r.thumb)} alt={r.name} loading="lazy" />}
									</button>
								))}
							</div>
						</ScrollArea>
					)}
				</div>
			</AdaptiveDialog>
		</Dialog>
	);
}
