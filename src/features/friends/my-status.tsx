import { useEffect, useState } from "react";
import type { MyStatus } from "@/bindings/MyStatus";
import type { Presence } from "@/bindings/Presence";
import { SwitchRow } from "@/components/fields";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { call } from "@/lib/ipc";
import { useBusy } from "@/lib/use-busy";
import { useFriends } from "@/stores/friends-store";
import { PresenceDot, usePresenceName } from "./presence";

/** The longest the text can be (Rust cuts the same: `MAX_TEXT`). */
const MAX_TEXT = 80;

const CHOICES: Presence[] = ["online", "away", "busy", "invisible"];

/**
 * **My status**, as in Steam and LoL: how my friends see me, a text of mine for when I am not in a
 * game and whether they see that I am in one. Rust keeps it and tells the server (`presence.rs`).
 */
export function MyStatusSection({ me, onError }: { me: MyStatus; onError: (e: unknown) => void }) {
	const { t } = useLang();
	const presenceName = usePresenceName();
	const [text, setText] = useState(me.text);
	useEffect(() => setText(me.text), [me.text]);
	const [busy, wrap] = useBusy();
	const save = (change: Partial<MyStatus>) =>
		void wrap(async () => {
			const state = await call("friends_status_set", { status: { ...me, ...change } });
			useFriends.getState().set(state);
			// Rust may have trimmed it to the same as before: then `me.text` does not change.
			if (change.text !== undefined) setText(state.me.text);
		}).catch(onError);
	const changed = text.trim() !== me.text;

	const hint: Record<Presence, string> = {
		online: t("After 10 minutes without using the app, you show as away."),
		away: t("You show as away until you change it."),
		busy: t("You get no notifications of messages or invitations; they wait for you here."),
		invisible: t(
			"Your friends see you as offline since now. If you write to them or receive their messages, they will notice.",
		),
	};

	return (
		<section className="flex flex-col gap-1.5 rounded-lg border p-2.5">
			<span className="font-medium">{t("Your status")}</span>
			<div className="flex flex-col gap-1.5 sm:flex-row">
				<Select
					value={me.presence}
					disabled={busy}
					onValueChange={(v) => save({ presence: v as Presence })}
				>
					<SelectTrigger className="w-full shrink-0 text-sm sm:w-40" aria-label={t("Your status")}>
						<SelectValue />
					</SelectTrigger>
					<SelectContent>
						{CHOICES.map((p) => (
							<SelectItem key={p} value={p}>
								<PresenceDot presence={p} decorative />
								{presenceName(p)}
							</SelectItem>
						))}
					</SelectContent>
				</Select>
				<div className="flex min-w-0 flex-1 gap-1.5">
					<Input
						value={text}
						maxLength={MAX_TEXT}
						placeholder={t("Status message (optional)")}
						aria-label={t("Status message (optional)")}
						autoComplete="off"
						onChange={(e) => setText(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter" && changed && !busy) save({ text });
						}}
					/>
					{changed && (
						<Button size="sm" disabled={busy} onClick={() => save({ text })}>
							{t("Save")}
						</Button>
					)}
				</div>
			</div>
			<span className="text-muted-foreground">{hint[me.presence]}</span>
			<SwitchRow
				label={t("Show when I'm in a game")}
				help={t(
					"Only the type of game, such as “Online multiplayer · 2v2”, instead of your message.",
				)}
				value={me.showGame}
				disabled={busy}
				onChange={(showGame) => save({ showGame })}
			/>
		</section>
	);
}
