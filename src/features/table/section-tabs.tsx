import { type ReactNode, useState } from "react";
import { DialogBody } from "@/components/ui/dialog";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { cn } from "@/lib/utils";

/** A tab of a game's settings. */
export type Section = { id: string; label: string; content: ReactNode };

/**
 * **The settings of a game in tabs** (Pablo, 2026-12-31): «Game», «Opponents», «Players»,
 * «Assists». The same in the panel of «Play», in the local game and in the online waiting room, so
 * that each thing is always in the same place whatever the mode.
 *
 * Every tab stays mounted: the waiting room keeps in them who has been invited and the deck being
 * changed, which would be lost on looking at another one.
 */
export function SectionTabs({
	sections,
	inDialog = false,
	steady = false,
}: {
	sections: Section[];
	/** Inside a dialog: the tabs stay in view and only their content scrolls. */
	inDialog?: boolean;
	/**
	 * Always as tall as the longest one: in a sheet that slides up from the bottom, the tabs would
	 * move away from the finger on changing.
	 */
	steady?: boolean;
}) {
	const [chosen, setChosen] = useState<string | null>(null);
	// Another mode may not have the tab that was open.
	const current = sections.some((s) => s.id === chosen) ? chosen : sections[0]?.id;
	const contents = sections.map((s) => (
		<TabsContent
			key={s.id}
			value={s.id}
			forceMount
			className={cn(
				"flex flex-col gap-2.5",
				steady
					? "col-start-1 row-start-1 data-[state=inactive]:invisible"
					: "data-[state=inactive]:hidden",
			)}
		>
			{s.content}
		</TabsContent>
	));
	return (
		<Tabs
			data-wrap-labels
			value={current ?? ""}
			onValueChange={setChosen}
			className={inDialog ? "min-h-0 flex-1" : undefined}
		>
			<TabsList className="w-full shrink-0 [[data-form-factor=phone]_&]:h-11">
				{sections.map((s) => (
					<TabsTrigger key={s.id} value={s.id} className="min-w-0">
						<span className="truncate">{s.label}</span>
					</TabsTrigger>
				))}
			</TabsList>
			{inDialog ? (
				// A minimum height on the desktop, so that the dialog does not jump from tab to tab.
				<DialogBody className="sm:min-h-[min(22rem,50dvh)]">
					<div className="p-1">{contents}</div>
				</DialogBody>
			) : steady ? (
				<div className="grid grid-cols-[minmax(0,1fr)]">{contents}</div>
			) : (
				contents
			)}
		</Tabs>
	);
}
