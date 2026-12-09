# Local development

Install Git, Rustup, and Node.js 22 or later. Run `bash scripts/bootstrap.sh`
to install the pinned Rust toolchain, WASM target, and Trunk.
Add `~/.cargo/bin` to your shell's PATH. Run `trunk serve` and open the
local URL it prints.

Run `cargo test --locked --workspace` for native tests. Run
`trunk build --release`, `npm ci`, `npx playwright install chromium`, and
`npm test` for the production bundle and browser checks.
