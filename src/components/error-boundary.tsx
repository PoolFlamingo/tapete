import { Component, type ReactNode } from "react";

import { standaloneTranslation as t } from "@/components/language-provider";
import { Button } from "@/components/ui/button";

/**
 * The interface's safety net: without this, a render error leaves the window **blank** and
 * nobody knows whether they have lost their deck. Here it says what happened and offers to
 * go back. It never replaces fixing the cause.
 */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
	state: { error: Error | null } = { error: null };

	static getDerivedStateFromError(error: Error) {
		return { error };
	}

	componentDidCatch(error: Error, info: unknown) {
		console.error("Tapete — interface error:", error, info);
	}

	render() {
		if (!this.state.error) return this.props.children;
		return (
			<div className="grid h-svh place-items-center bg-background p-6 text-foreground">
				<div className="flex max-w-md flex-col items-center gap-3 text-center">
					<h1 className="text-sm font-semibold">{t("Something went wrong on screen")}</h1>
					<p className="text-xs text-muted-foreground">
						{t(
							"Your decks are safe: they live in the local library, not on this screen. You can go back and try again.",
						)}
					</p>
					<pre className="max-h-40 w-full overflow-auto rounded-md border bg-muted/40 p-2 text-left text-[11px] text-muted-foreground select-text">
						{this.state.error.message}
					</pre>
					<div className="flex gap-2">
						<Button size="sm" onClick={() => this.setState({ error: null })}>
							{t("Back")}
						</Button>
						<Button size="sm" variant="outline" onClick={() => window.location.reload()}>
							{t("Reload the window")}
						</Button>
					</div>
				</div>
			</div>
		);
	}
}
