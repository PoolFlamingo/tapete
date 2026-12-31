import { useEffect, useRef, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { ReminderMoment } from "@/bindings/ReminderMoment";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { MAX_NOTE_LENGTH } from "./note-logic";
import * as op from "./operations";
import { useReminders } from "./reminder-store";
import {
	MOMENT_NAMES,
	MOMENTS,
	momentsEntered,
	remindersFor,
	type Snapshot,
	snapshotOf,
	startKey,
	turnStarts,
} from "./reminders";
import { useScreen } from "./screen";

/**
 * **Reminders on a card** (Pablo, 2026-12-06): a private note attached to a card that goes off at a
 * moment of my turn. The engine only keeps it; `useReminderWatcher` decides when it goes off.
 */

const close = () => useScreen.getState().open(null);

/** The dialog to write a reminder on a card and choose its moment. */
export function ReminderDialog({ card }: { card: CardId }) {
	const { t } = useLang();
	const name = useTable((s) => s.cards[card]?.origin?.name);
	const [text, setText] = useState("");
	const [at, setAt] = useState<ReminderMoment>("turnStart");
	const clean = text.trim();
	const done = () => {
		if (!clean) return;
		close();
		void perform({ type: "reminder", card: card, text: clean, at: at });
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={clean !== ""}>
				<DialogHeader>
					<DialogTitle>
						{name ? t("Remind me about {card}", { card: name }) : t("Remind me")}
					</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					value={text}
					maxLength={MAX_NOTE_LENGTH}
					placeholder={t("What should I remember?")}
					onChange={(e) => setText(e.target.value)}
					onKeyDown={(e) => {
						if (e.key === "Enter") {
							e.preventDefault();
							done();
						}
					}}
				/>
				<Row label={t("When##reminder")}>
					<SelectField
						value={at}
						onChange={setAt}
						width="w-52"
						ariaLabel={t("When##reminder")}
						options={MOMENTS.map((m) => ({ value: m, label: t(MOMENT_NAMES[m]) }))}
					/>
				</Row>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={done} disabled={!clean}>
						{t("Add reminder")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * Watches the table and raises my reminders when their moment starts. What is already there when
 * it starts looking (opening the table, coming back from a replay) does not go off; a replay
 * raises nothing. In a local game «me» is the viewed player: switching to them when their turn has
 * started (following the turn) still raises their start-of-turn reminders.
 */
export function useReminderWatcher() {
	const prev = useRef<Snapshot | null>(null);
	const viewing = useRef<number | null>(null);
	const started = useRef(new Set<string>());
	useEffect(() => {
		const check = () => {
			const reminders = useReminders.getState();
			if (useReplay.getState().isActive != null) {
				prev.current = null;
				reminders.clear();
				return;
			}
			const m = useTable.getState();
			const next = snapshotOf(m);
			const key = startKey(next);
			if (prev.current === null) {
				if (key !== null) started.current.add(key);
				prev.current = next;
				viewing.current = m.me;
				return;
			}
			if (viewing.current !== m.me) {
				// Another viewed player: what is on screen was someone else's; compare from here.
				viewing.current = m.me;
				reminders.clear();
				prev.current = next;
			}
			const moments: ReminderMoment[] = [];
			if (turnStarts(next, m.me, started.current) && key !== null) {
				started.current.add(key);
				moments.push("turnStart");
			}
			moments.push(...momentsEntered(prev.current, next, m.me));
			for (const moment of moments) {
				reminders.raise(remindersFor(m.general?.notes, m.me, moment), next.turn);
			}
			prev.current = next;
		};
		check();
		const stopTable = useTable.subscribe(check);
		const stopReplay = useReplay.subscribe(check);
		return () => {
			stopTable();
			stopReplay();
			useReminders.getState().clear();
		};
	}, []);
}

/** The reminders that have gone off: a card each, dismissed by tapping; «Pass anyway» if a turn pass waits. */
export function ReminderToasts() {
	const { t } = useLang();
	const items = useReminders((s) => s.items);
	const blocking = useReminders((s) => s.blocking);
	const cards = useTable((s) => s.cards);
	if (items.length === 0) return null;
	return (
		<div className="pointer-events-none absolute inset-x-2 top-[10%] z-[7100] flex flex-col items-center gap-1.5">
			{items.map((n) => (
				<button
					key={n.id}
					type="button"
					onClick={() => useReminders.getState().dismiss(n.id)}
					className="pointer-events-auto flex max-w-full items-center gap-2 rounded-lg border-2 border-primary bg-black/85 px-3 py-2 text-left text-xs text-white shadow-2xl sm:max-w-sm"
				>
					<Icon icon="lucide:bell-ring" className="size-4 shrink-0 text-primary" />
					<span className="min-w-0 flex-1">
						{n.card != null && cards[n.card]?.origin?.name && (
							<span className="block truncate text-[10px] text-white/60">
								{cards[n.card]?.origin?.name}
							</span>
						)}
						<span className="block break-words">{n.text}</span>
					</span>
					<Icon icon="lucide:x" className="size-3.5 shrink-0 opacity-60" />
				</button>
			))}
			{blocking && (
				<Button
					size="sm"
					className="pointer-events-auto rounded-full shadow-lg"
					onClick={() => {
						useReminders.getState().clear();
						void op.passAfterReminders();
					}}
				>
					{t("Pass anyway")}
				</Button>
			)}
		</div>
	);
}
