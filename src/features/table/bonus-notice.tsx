import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";

/** How long the notice stays visible, in ms (there has to be time to decide). */
const BONUS_NOTICE_MS = 20_000;

/**
 * **The notice of the bonus from an equipment or aura** when attaching it: a
 * card with the bonus in large, which equipment it is and to which creature, and
 * two buttons. It is deliberately more striking than an ordinary notice: it is
 * a decision of the player (the engine does not add the bonus by itself) and it
 * used to be overlooked.
 */
export function notifyBonus(o: {
	equipo: string;
	criatura: string;
	/** Already signed: "+2/+2". */
	bono: string;
	alSumar: () => void;
}) {
	toast.custom(
		(id) => (
			<BonusNotice
				{...o}
				alSumar={() => {
					toast.dismiss(id);
					o.alSumar();
				}}
				alCerrar={() => toast.dismiss(id)}
			/>
		),
		{ duration: BONUS_NOTICE_MS },
	);
}

function BonusNotice({
	equipo: team,
	criatura: creature,
	bono: bonus,
	alSumar: onAdd,
	alCerrar: onClose,
}: {
	equipo: string;
	criatura: string;
	bono: string;
	alSumar: () => void;
	alCerrar: () => void;
}) {
	const { t } = useLang();
	return (
		<div className="w-[340px] rounded-xl border-2 border-primary bg-popover p-3 text-popover-foreground shadow-2xl ring-4 ring-primary/25">
			<div className="mb-2 flex items-center gap-1.5 text-[10px] font-semibold tracking-wide text-primary uppercase">
				<Icon icon="game-icons:crossed-swords" className="size-3.5" />
				{t("Bonus on attach")}
			</div>
			<div className="flex items-center gap-3">
				<span className="animate-pulse rounded-lg bg-primary px-3 py-1.5 text-2xl font-extrabold text-primary-foreground tabular-nums [animation-iteration-count:4]">
					{bonus}
				</span>
				<div className="min-w-0 text-xs">
					<div className="truncate font-semibold">{team}</div>
					<div className="truncate text-muted-foreground">→ {creature}</div>
				</div>
			</div>
			<div className="mt-3 flex gap-2">
				<Button className="flex-1" onClick={onAdd}>
					{t("Add {bono}", { bono: bonus })}
				</Button>
				<Button variant="outline" onClick={onClose}>
					{t("Not now")}
				</Button>
			</div>
		</div>
	);
}
