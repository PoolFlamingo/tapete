import { useLang } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { waitingFor } from "./waiting";

/** «Waiting for: Ana», next to the turn (with more than one player). */
export function WaitingChip() {
	const { t } = useLang();
	const several = useTable((s) => s.seats.length > 1);
	const who = useTable((s) => {
		const id = waitingFor(s.log, s.general?.turn.active ?? null);
		return id === null ? null : (s.players[id]?.name ?? null);
	});
	if (!several || who === null) return null;
	return (
		<span className="max-w-40 truncate rounded-md bg-white/10 px-1.5 py-0.5 text-xs">
			{t("Waiting for: {name}", { name: who })}
		</span>
	);
}
