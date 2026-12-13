import { useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { NONE, useTable } from "@/stores/table-store";
import { perform } from "../actions";
import {
	effectName,
	LANDWALKS,
	NUMBERED_KEYWORDS,
	PLAYER_EFFECTS,
	PROTECTIONS,
	playerEffectKind,
} from "../combat-names";
import { withTemporary } from "../counters";
import { useScreen } from "../screen";

/**
 * **A player's effects on combat** (the combat assistance): what changes combat and is not a
 * permanent of the catalogue (a Fog, Falter, Holy Day, a double damage of a turn…). Each one is
 * marked on the player (`CombatEffect`); «Only this turn» puts the `~` that the engine removes
 * when the turn passes. Whoever casts it marks it on whoever it affects.
 */
export function CombatEffectsDialog({ player }: { player: PlayerId }) {
	const { t } = useLang();
	const name = useTable((s) => s.players[player]?.name ?? "?");
	const marked = useTable((s) => s.players[player]?.combatEffects ?? NONE);
	const [thisTurn, setThisTurn] = useState(true);
	const [n, setN] = useState(2);
	const close = () => useScreen.getState().open(null);
	const set = (effect: string, value: boolean) =>
		void perform({ type: "combatEffect", player, effect, value });
	const add = (kind: string) => set(thisTurn ? `~${kind}` : kind, true);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Combat effects of {name}", { name })}</DialogTitle>
					<DialogDescription>
						{t(
							"What changes combat and is not a card on the battlefield: a Fog, «creatures can't block», double damage… The combat assistance takes it into account.",
						)}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					<div className="flex flex-col gap-2.5 p-1">
						{marked.length > 0 && (
							<ul className="flex flex-col gap-1">
								{marked.map((e) => (
									<li
										key={e}
										className="flex items-center gap-2 rounded-md border px-2.5 py-1 text-xs"
									>
										<Icon icon="game-icons:sword-clash" className="size-4 shrink-0" />
										<span className="min-w-0 flex-1 truncate">
											{effectName(e, t)}
											{e.startsWith("~") && (
												<span className="text-muted-foreground"> · {t("this turn")}</span>
											)}
										</span>
										<Button
											size="icon"
											variant="ghost"
											className="size-7 shrink-0"
											aria-label={t("Remove")}
											onClick={() => set(e, false)}
										>
											<Icon icon="lucide:trash-2" className="size-3.5" />
										</Button>
									</li>
								))}
							</ul>
						)}
						<SwitchRow
							label={t("Only this turn")}
							help={t("It goes away by itself when the turn passes, like a Fog.")}
							value={thisTurn}
							onChange={setThisTurn}
						/>
						<div className="flex flex-col gap-1">
							{PLAYER_EFFECTS.filter((e) => !e.numbered).map((e) => (
								<Button
									key={e.kind}
									variant="outline"
									size="sm"
									className="justify-start"
									disabled={marked.includes(thisTurn ? `~${e.kind}` : e.kind)}
									onClick={() => add(e.kind)}
								>
									<Icon icon="lucide:plus" />
									<span className="truncate">{t(e.name)}</span>
								</Button>
							))}
						</div>
						<div className="flex flex-wrap items-center gap-2">
							<NumberField value={n} onChange={(v) => setN(v ?? 1)} min={1} max={99} step={1} />
							{PLAYER_EFFECTS.filter((e) => e.numbered).map((e) => (
								<Button
									key={e.kind}
									variant="outline"
									size="sm"
									className="min-w-0"
									onClick={() => add(playerEffectKind(e.kind, Math.max(1, Math.round(n))))}
								>
									<Icon icon="lucide:plus" />
									<span className="truncate">{t(e.name, { n: Math.max(1, Math.round(n)) })}</span>
								</Button>
							))}
						</div>
					</div>
				</DialogBody>
				<DialogFooter>
					<Button size="sm" onClick={close}>
						{t("Done")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * **A combat keyword with a number or a type** on some cards (the combat assistance): Toxic 2,
 * Bushido 1, Protection from red, Islandwalk… Stored as a keyword counter in its canonical
 * English form (`table_engine::combat::traits`); `temporary`, until end of turn.
 */
export function CombatMarkDialog({ cards, temporary }: { cards: CardId[]; temporary: boolean }) {
	const { t } = useLang();
	const [n, setN] = useState(1);
	const close = () => useScreen.getState().open(null);
	const put = (kind: string) => {
		void perform({
			type: "keywordCounter",
			cards,
			keyword: withTemporary(kind, temporary),
			value: true,
		});
		close();
	};
	const count = Math.max(1, Math.round(n));
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>
						{temporary ? t("Combat keyword until end of turn") : t("Combat keyword")}
					</DialogTitle>
					<DialogDescription>
						{t("The ones that carry a number or a type. The combat assistance reads them.")}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					<div className="flex flex-col gap-2.5 p-1">
						<div className="flex flex-wrap items-center gap-1.5">
							<NumberField value={n} onChange={(v) => setN(v ?? 1)} min={1} max={99} step={1} />
							{NUMBERED_KEYWORDS.map((k) => (
								<Button
									key={k.kind}
									variant="outline"
									size="sm"
									onClick={() => put(`${k.kind} ${count}`)}
								>
									{t(k.name, { n: count })}
								</Button>
							))}
						</div>
						<div className="flex flex-wrap gap-1.5">
							{PROTECTIONS.map((p) => (
								<Button
									key={p.kind}
									variant="outline"
									size="sm"
									onClick={() => put(`Protection from ${p.kind}`)}
								>
									{t(p.name)}
								</Button>
							))}
						</div>
						<div className="flex flex-wrap gap-1.5">
							{LANDWALKS.map((w) => (
								<Button
									key={w.kind}
									variant="outline"
									size="sm"
									onClick={() => put(`${w.kind}walk`)}
								>
									{t(w.name)}
								</Button>
							))}
						</div>
					</div>
				</DialogBody>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
