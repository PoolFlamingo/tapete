import { useState } from "react";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useUi } from "@/stores/ui-store";

/**
 * **The «Combat assistance» switch** of a game's settings (local, online and solo): the engine
 * proposes the account of each combat (`table_engine::combat`) and the defender confirms it.
 * Off by default (Pablo, 2026-12-13): without it there is no combat panel and each player
 * counts their life by hand. It is chosen before the game starts and stays fixed during it;
 * the app remembers the last choice.
 */
export function CombatSwitch({
	value,
	onChange,
	forced = false,
}: {
	value: boolean;
	onChange: (v: boolean) => void;
	/** On whatever was chosen: the ghosts that fight need it. */
	forced?: boolean;
}) {
	const { t } = useLang();
	const [how, setHow] = useState(false);
	return (
		<>
			<SwitchRow
				label={t("Combat assistance")}
				help={
					forced
						? t("The ghosts that fight need it.")
						: t(
								"Works out each combat: who can block whom, the damage with trample, lifelink, deathtouch, first strike, infect… and which creatures would die. The defender confirms it with one tap. Off, everyone counts their life by hand. It can't be changed during the game.",
							)
				}
				value={value || forced}
				disabled={forced}
				onChange={(v) => {
					useUi.getState().setTableSettings({ combat: v });
					onChange(v);
				}}
			/>
			<div className="-mt-1 flex justify-end">
				<Button size="xs" variant="ghost" onClick={() => setHow(true)}>
					<Icon icon="lucide:circle-help" />
					{t("How the combat assistance works")}
				</Button>
			</div>
			<CombatHowItWorks isOpen={how} onClose={() => setHow(false)} />
		</>
	);
}

function CombatHowItWorks({ isOpen, onClose }: { isOpen: boolean; onClose: () => void }) {
	const { t } = useLang();
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("How the combat assistance works")}</DialogTitle>
					<DialogDescription>
						{t(
							"The table does the arithmetic of each combat; the players still decide everything.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5 text-xs text-foreground/90">
					<p>
						{t(
							"Attack as always, by dropping your creatures on a player or with an arrow («Attack / target»); they tap, unless they have vigilance. The defender blocks with an arrow from their creature to the attacker («Attack / target» or «Block…» in its menu), from the combat panel or by dropping the creature on the attacker's row.",
						)}
					</p>
					<p>
						{t(
							"The panel shows what would happen: the damage each player takes, the poison, the commander damage, the life gained and the creatures that would die. If something is not right, the totals can be corrected before confirming.",
						)}
					</p>
					<p>
						{t(
							"It reads the keywords of each card, the ones you put on it by hand (also until end of turn), what its Auras and Equipment give it and known cards like Arcades or Furnace of Rath. A Fog or «creatures can't block» is marked on the player, from their life's menu.",
						)}
					</p>
					<p>
						{t(
							"It never forbids anything: an illegal block is only warned about. The creatures that would die are not moved: their controller sends them to the graveyard with one tap.",
						)}
					</p>
					<p>
						{t(
							"It is chosen when the game is created and can't be changed during it. The same choice is used for “Another game”.",
						)}
					</p>
				</div>
				<DialogFooter>
					<Button size="sm" onClick={onClose}>
						{t("Got it")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
