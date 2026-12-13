import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { Playmat } from "@/bindings/Playmat";
import type { PlaymatLook } from "@/bindings/PlaymatLook";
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
import { PlaymatPicture, PlaymatVeil } from "./playmat-layers";
import { WHOLE } from "./playmat-look";
import { useScreen } from "./screen";

const FACTORY_LOOK: PlaymatLook = { veil: 40, blur: 0, veilRadius: WHOLE, blurRadius: WHOLE };

/** How long the “saved” notice stays after changing the image. */
const NOTICE_MS = 9000;

/**
 * **A deck's playmat**: an image from the computer or the art of a Scryfall
 * card, with a veil so that the cards read and a blur, each with its intensity
 * and its radius (`playmat-look.ts`: from the edges towards the centre, like a
 * vignette). Free and the user's (it goes into the image store). Without its own
 * playmat, the general one shows. On changing or removing the image, a notice
 * says that it was saved and stays some seconds.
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
	const [look, setLookState] = useState<PlaymatLook>(FACTORY_LOOK);
	const [notice, setNotice] = useState<"saved" | "removed" | null>(null);
	const noticeTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
	const showNotice = (n: "saved" | "removed") => {
		clearTimeout(noticeTimer.current);
		setNotice(n);
		noticeTimer.current = setTimeout(() => setNotice(null), NOTICE_MS);
	};
	useEffect(() => () => clearTimeout(noticeTimer.current), []);
	const [q, setQ] = useState("");
	const [results, setResults] = useState<CardSummary[]>([]);
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		// Closing or switching between the deck's and the general one leaves the notice behind.
		clearTimeout(noticeTimer.current);
		setNotice(null);
		if (!isOpen) return;
		call("table_playmat_get", { deck })
			.then((mat) => {
				setPlaymat(mat);
				if (mat)
					setLookState({
						veil: mat.veil,
						blur: mat.blur,
						veilRadius: mat.veilRadius,
						blurRadius: mat.blurRadius,
					});
			})
			.catch(() => setPlaymat(null));
	}, [isOpen, deck]);

	const put = async (origin: PlaymatSource | null) => {
		setBusy(true);
		try {
			setPlaymat(await call("table_playmat_set", { deck, origin: origin, look }));
			useScreen.getState().notifyPlaymat();
			showNotice(origin ? "saved" : "removed");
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

	// While dragging only the preview changes; on releasing, it is saved.
	const setLook = (part: Partial<PlaymatLook>) => setLookState((l) => ({ ...l, ...part }));
	const saveLook = (part: Partial<PlaymatLook>) => {
		const l = { ...look, ...part };
		setLookState(l);
		if (playmat)
			void call("table_playmat_settings", { deck, look: l })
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
								<PlaymatPicture
									src={artUrl(playmat.blob, 1000)}
									blur={look.blur / 2}
									blurRadius={look.blurRadius}
								/>
								<PlaymatVeil opacity={look.veil / 100} radius={look.veilRadius} />
							</>
						) : (
							<div className="flex size-full items-center justify-center text-xs text-muted-foreground">
								{t("No playmat: the theme background.")}
							</div>
						)}
					</div>
					{notice && (
						<p
							role="status"
							className="flex items-center gap-1.5 text-xs text-emerald-600 dark:text-emerald-400"
						>
							<Icon icon="lucide:circle-check" className="size-3.5 shrink-0" />
							{notice === "removed"
								? t("Playmat removed.")
								: general
									? t("Image saved as the general playmat.")
									: t("Image saved as this deck's playmat.")}
						</p>
					)}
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
							value={look.veil}
							onChange={(v) => setLook({ veil: v })}
							onDrop={(v) => saveLook({ veil: v })}
							min={0}
							max={90}
							suffix=" %"
						/>
						<SliderRow
							label={t("Blur")}
							value={look.blur}
							onChange={(v) => setLook({ blur: v })}
							onDrop={(v) => saveLook({ blur: v })}
							min={0}
							max={20}
							suffix=" px"
						/>
						<SliderRow
							label={t("Dim radius")}
							value={look.veilRadius}
							onChange={(v) => setLook({ veilRadius: v })}
							onDrop={(v) => saveLook({ veilRadius: v })}
							min={0}
							max={WHOLE}
							suffix=" %"
						/>
						<SliderRow
							label={t("Blur radius")}
							value={look.blurRadius}
							onChange={(v) => setLook({ blurRadius: v })}
							onDrop={(v) => saveLook({ blurRadius: v })}
							min={0}
							max={WHOLE}
							suffix=" %"
						/>
						<p className="col-span-full text-[11px] text-muted-foreground">
							{t(
								"The radius is how far each effect reaches from the edges towards the centre: at 100 % it covers the whole playmat; lower, the centre stays clear, like a vignette.",
							)}
						</p>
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
