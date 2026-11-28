/**
 * What is run on EACH file that goes into a commit (judlex pattern).
 *
 * 🛑 It only touches what is in the index: here things are FIXED (formatting,
 * applying Biome's safe fixes) and lint-staged adds the file again; the
 * `pre-commit` CHECKS the whole project.
 */
const config = {
	"*.{ts,tsx,js,jsx,mjs,cjs}": ["biome check --write --no-errors-on-unmatched"],
	"!(pnpm-lock).{json,html}": ["biome format --write --no-errors-on-unmatched"],
	// 🛑 Bare `rustfmt` on the files in the index, NEVER `cargo fmt`, which
	// formats the whole crate and would put into the commit files nobody touched.
	// `--edition 2021` is not optional: without it rustfmt assumes 2015 and leaves
	// the file as it was without saying anything.
	"src-tauri/**/*.rs": ["rustfmt --edition 2021"],
};

export default config;
