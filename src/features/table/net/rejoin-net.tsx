import { useEffect, useState } from "react";
import type { RejoinInfo } from "@/bindings/RejoinInfo";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { useJob } from "@/stores/job-store";
import { useNet } from "@/stores/net-store";
import { rejoinNet } from "./net-connection";

/**
 * **Returning to an online game** this guest dropped from (it got cut, the app
 * was closed…): Rust remembers the code (`net/rejoin.rs`) and the host gives
 * them back their seat. It appears in the "Play" entry while not in another
 * online game.
 */
export function RejoinNet() {
	const { t, lang } = useLang();
	const [rejoin, setRejoin] = useState<RejoinInfo | null>(null);
	const online = useNet((s) => s.papel !== null);
	const job = useJob((s) => s.actual !== null);
	useEffect(() => {
		if (online) return;
		call("net_rejoin_info")
			.then(setRejoin)
			.catch(() => setRejoin(null));
	}, [online]);
	if (!rejoin || online) return null;
	const when = new Intl.DateTimeFormat(localeOf(lang), {
		dateStyle: "short",
		timeStyle: "short",
	}).format(new Date(rejoin.cuandoMs));
	const forget = () => {
		setRejoin(null);
		void call("net_rejoin_forget").catch(() => {});
	};
	const rejoinGame = async () => {
		if (!(await rejoinNet())) {
			// It was already gone (Rust forgets it if the host rejects it).
			call("net_rejoin_info")
				.then(setRejoin)
				.catch(() => setRejoin(null));
		}
	};
	return (
		<section className="flex flex-col gap-2.5 rounded-lg border border-primary/40 bg-primary/5 p-2.5">
			<h3 className="text-xs font-semibold">{t("Unfinished online game")}</h3>
			<p className="text-xs text-muted-foreground">
				{t("You got disconnected from an online game ({cuando}).", { cuando: when })}
			</p>
			<div className="flex gap-2.5">
				<Button size="sm" className="flex-1" disabled={job} onClick={() => void rejoinGame()}>
					<Icon icon="lucide:plug" className="size-3.5" />
					{t("Back to the game")}
				</Button>
				<Button size="sm" variant="outline" onClick={forget}>
					<Icon icon="lucide:x" className="size-3.5" />
					{t("Forget")}
				</Button>
			</div>
		</section>
	);
}
