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
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { FACTORY_MAT_NAMES, FACTORY_MATS, hasCloth, matBackground, validMat } from "./factory-mats";
import { useScreen } from "./screen";

/**
 * **A deck's playmat**: an image from the computer or the art of a Scryfall
 * card, with a veil so that the cards read. Free and the user's (it goes into
 * the image store). Without its own playmat, the general one shows.
 */
export function PlaymatDialog({
	isOpen,
	onClose,
	deckId,
	inGame = false,
}: {
	isOpen: boolean;
	onClose: () => void;
	deckId: string | null;
	/** With the game open, the new playmat is taken into it so that the others
	 *  see it (`table_playmat_in_game`: if that of the deck I play did not change, nothing). */
	inGame?: boolean;
}) {
	const { t, message: errorMessage } = useLang();
	const factoryMat = useUi((s) => validMat(s.table.factoryMat));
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
					setVeil(mat.veil);
					setBlur(mat.blur);
				}
			})
			.catch(() => setPlaymat(null));
	}, [isOpen, deck]);

	const put = async (origin: PlaymatSource | null) => {
		setBusy(true);
		try {
			setPlaymat(await call("table_playmat_set", { deck, origin: origin, veil: veil, blur: blur }));
			useScreen.getState().notifyPlaymat();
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
			filters: [{ name: t("Images"), extensions: ["png", "jpg", "jpeg", "webp"] }],
		});
		if (paths?.[0]) await put({ type: "file", path: paths[0] });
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
				.then(() => useScreen.getState().notifyPlaymat())
				.catch(() => {});
	};

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-2xl" unsavedChanges={false} busy={busy}>
				<DialogHeader>
					<DialogTitle>{t("Playmat")}</DialogTitle>
					<DialogDescription>
						{t(
							"The background of your side of the table. Other players will see it as is in online games.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5">
					<label className="flex items-center gap-2.5 text-xs">
						<Switch checked={general} onCheckedChange={setGeneral} />
						{t("General (for decks without their own playmat)")}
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
								{t("No playmat: the theme background.")}
							</div>
						)}
					</div>
					<div className="flex flex-col gap-1.5">
						<span className="text-xs text-foreground/90">
							{t("When you have no playmat of your own, paint the table with:")}
						</span>
						<div className="flex flex-wrap gap-1.5 p-1">
							{FACTORY_MATS.map((m) => (
								<button
									key={m}
									type="button"
									aria-pressed={factoryMat === m}
									onClick={() => useUi.getState().setTableSettings({ factoryMat: m })}
									className={cn(
										"flex items-center gap-1.5 rounded-full border py-1 pr-2.5 pl-1 text-xs",
										factoryMat === m ? "border-primary bg-primary/15" : "bg-muted/40",
									)}
								>
									<span
										className={cn(
											"size-5 rounded-full border border-white/20",
											!hasCloth(m) && "bg-gradient-to-b from-background to-muted",
										)}
										style={matBackground(m)}
									/>
									{t(FACTORY_MAT_NAMES[m])}
								</button>
							))}
						</div>
					</div>
					<div className="grid grid-cols-2 gap-2.5">
						<SliderRow
							label={t("Dim")}
							value={veil}
							onChange={setVeil}
							onDrop={(v) => settings(v, blur)}
							min={0}
							max={90}
							suffix=" %"
						/>
						<SliderRow
							label={t("Blur")}
							value={blur}
							onChange={setBlur}
							onDrop={(d) => settings(veil, d)}
							min={0}
							max={20}
							suffix=" px"
						/>
					</div>
					<div className="flex gap-2.5">
						<Button size="sm" variant="outline" onClick={() => void fromFile()} disabled={busy}>
							<Icon icon="lucide:folder-open" className="size-3.5" />
							{t("Image from your computer…")}
						</Button>
						<Button
							size="sm"
							variant="ghost"
							onClick={() => void put(null)}
							disabled={busy || !playmat}
						>
							<Icon icon="lucide:trash-2" className="size-3.5" />
							{t("Remove")}
						</Button>
					</div>
					<div className="flex gap-2.5" data-filter="">
						<Input
							value={q}
							onChange={(e) => setQ(e.target.value)}
							onKeyDown={(e) => e.key === "Enter" && void search()}
							placeholder={t("Art from a Scryfall card…")}
							className="h-7 text-xs"
						/>
						<Button size="sm" onClick={() => void search()} disabled={busy}>
							{busy ? (
								<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
							) : (
								<Icon icon="lucide:search" className="size-3.5" />
							)}
							{t("Search")}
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
										onClick={() => void put({ type: "scryfall", scryfallId: r.id })}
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
