// Starts a finished run again if what failed is jobs GitHub had no machine for
// (`release-macos-retry.yml`, in GitHub Actions).
//
//   node scripts/retry-macos.mjs <run id>

import { execFileSync } from "node:child_process";
import { failedJobs, hadNoRunner } from "./release-notes.mjs";

const id = process.argv[2];
const repo = process.env.GITHUB_REPOSITORY;
const gh = (...p) => execFileSync("gh", p, { encoding: "utf8" }).trim();

const failed = failedJobs(JSON.parse(gh("run", "view", id, "--repo", repo, "--json", "jobs")).jobs);
const waiting = failed.filter((job) =>
	hadNoRunner(
		JSON.parse(gh("api", `repos/${repo}/check-runs/${job.databaseId}/annotations`)).map(
			(a) => a.message,
		),
	),
);
if (!waiting.length) {
	console.log("Nothing failed for lack of a machine: it is left as it is.");
} else {
	console.log(`GitHub had no machine for: ${waiting.map((j) => j.name).join(", ")}. Again.`);
	// With a real failure next to it, only the one without a machine: the other would fail again.
	const what =
		waiting.length === failed.length ? ["--failed"] : ["--job", String(waiting[0].databaseId)];
	gh("run", "rerun", ...(what[0] === "--failed" ? [id] : []), ...what, "--repo", repo);
}
