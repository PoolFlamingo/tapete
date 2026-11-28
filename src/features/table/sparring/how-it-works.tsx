import { AdaptiveDialog } from "@/components/adaptive-dialog";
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

/**
 * **Cómo funciona el sparring** (`capturas/playgroup/84-sparring-cutthroat.jpg`):
 * sale la primera vez que se enciende (con «Empezar el sparring») y desde
 * «Cómo funciona» del panel.
 */
export function HowItWorks({
	abierto: isOpen,
	primeraVez: firstTime,
	onCerrar: onClose,
}: {
	abierto: boolean;
	primeraVez: boolean;
	onCerrar: () => void;
}) {
	const { t } = useLang();
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle className="flex items-center gap-2">
						<Icon icon="game-icons:ghost" className="size-4 text-primary" />
						{t("How sparring works")}
					</DialogTitle>
					<DialogDescription>
						{t(
							"A ghost opponent reacts to some of your plays, the way a Commander table would: it counters what you cast, removes threats as they hit the battlefield and wipes the board when you pass the turn with lots of creatures.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5 text-xs text-foreground/90">
					<p>
						{t(
							"No AI and no rules engine: just tables of when each thing tends to happen (more toward the middle of the game) and about 120 real interaction cards.",
						)}
					</p>
					<p>
						{t(
							"It has its limits: it doesn't cast what it couldn't pay for (in round N it has N mana, except free spells like Force of Will), it respects hexproof and, of your lands, it only touches the very strong ones, like Gaea's Cradle.",
						)}
					</p>
					<p>
						{t(
							"It plays fair: it never looks at your hand. Three ways to respond: “Resolve it” applies it for you, “I have an answer” cancels it and “Doesn't apply” dismisses it if it makes no sense. Enter, A and Esc do the same.",
						)}
					</p>
				</div>
				<DialogFooter>
					<Button size="sm" onClick={onClose}>
						{firstTime ? t("Start sparring") : t("Got it")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
