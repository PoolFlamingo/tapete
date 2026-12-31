import { Progress } from "@/components/ui/progress";
import { cn } from "@/lib/utils";
import { useJob } from "@/stores/job-store";

/**
 * How the table job goes (preparing the decks), or nothing without one. 🛑 The progress is read
 * only here: whoever needs to know whether there is a job asks `useTableBusy`, because reading the
 * progress repaints its component with every notice, and the whole "Play" screen is a lot to repaint.
 */
export function TableJobProgress({
	className,
	textClassName,
}: {
	className?: string;
	textClassName?: string;
}) {
	const job = useJob((s) => (s.current?.kind === "table" ? s.current : null));
	if (!job) return null;
	return (
		<div className={cn("flex flex-col gap-1", className)}>
			<span className={cn("text-xs", textClassName)}>{job.phase}</span>
			<Progress value={job.total ? (job.doneCount / job.total) * 100 : 0} />
		</div>
	);
}

/** Whether a table job is running. */
export function useTableBusy(): boolean {
	return useJob((s) => s.current?.kind === "table");
}
