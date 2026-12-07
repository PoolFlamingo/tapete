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
 * **The «Phases» switch** of a game's settings (local, online and solo): a step indicator that the
 * active player moves. It is chosen before the game starts and stays fixed during it (the engine
 * has no action to change it); the app remembers the last choice.
 */
export function PhasesSwitch({
	value,
	onChange,
}: {
	value: boolean;
	onChange: (v: boolean) => void;
}) {
	const { t } = useLang();
	const [how, setHow] = useState(false);
	return (
		<>
			<SwitchRow
				label={t("Phases")}
				help={t(
					"A phase marker that the active player moves. It doesn't force anything: it lets everyone know which step you're at and makes your reminders go off at the exact moment. It can't be changed during the game.",
				)}
				value={value}
				onChange={(v) => {
					useUi.getState().setTableSettings({ phases: v });
					onChange(v);
				}}
			/>
			<div className="-mt-1 flex justify-end">
				<Button size="xs" variant="ghost" onClick={() => setHow(true)}>
					<Icon icon="lucide:circle-help" />
					{t("How phases work")}
				</Button>
			</div>
			<PhasesHowItWorks isOpen={how} onClose={() => setHow(false)} />
		</>
	);
}

function PhasesHowItWorks({ isOpen, onClose }: { isOpen: boolean; onClose: () => void }) {
	const { t } = useLang();
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("How phases work")}</DialogTitle>
					<DialogDescription>
						{t(
							"A strip with the five steps of the turn (Beginning, Main, Combat, Main 2 and End) that everyone at the table sees.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5 text-xs text-foreground/90">
					<p>
						{t(
							"Only the active player moves it, by tapping a step. It also goes to Combat by itself when you attack, and every turn starts again at the Beginning.",
						)}
					</p>
					<p>
						{t(
							"It never blocks anything and there is no priority or stack that resolves by itself: it is a marker so that everyone knows where you are.",
						)}
					</p>
					<p>
						{t(
							"With phases on, your reminders go off exactly when their step starts. Without them they still go off at the start and end of your turn and when you attack.",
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
