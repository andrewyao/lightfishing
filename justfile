# Every gate a commit must pass.
check: fmt test clippy wasm web

fmt:
    cargo fmt --check

test:
    cargo test --workspace

clippy:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p client --target wasm32-unknown-unknown -- -D warnings

wasm:
    cargo check -p game -p art -p client --target wasm32-unknown-unknown

web:
    cd crates/client && trunk build

# Play it at http://127.0.0.1:8080
serve:
    cd crates/client && trunk serve --release --address 127.0.0.1 --port 8080

# The pairing relay for fishing with a phone, deployed to Cloudflare.
relay:
    cd relay && npx --yes wrangler@4 deploy

# The relay, at ws://127.0.0.1:8787. Open the game with
# ?relay=ws://127.0.0.1:8787/pair/ to use it.
relay-dev:
    cd relay && npx --yes wrangler@4 dev --ip 127.0.0.1 --port 8787

# Headless PNGs of the game in each of its states.
scenes out="target/scenes" quality="high":
    cargo run --release -p client --example scenes -- {{out}} {{quality}}

# How often made-up anglers land each fish on each rod, to tune them by.
tally:
    cargo run --release -p game --example tally

# Plays the served page through in two Chromes, one the phone. Needs `just
# serve`, `just relay-dev`, and PLAYWRIGHT set to a playwright-core.
play mode="webgpu":
    CHANNEL=chrome node scripts/play.mjs target/play {{mode}} land
    CHANNEL=chrome node scripts/play.mjs target/play {{mode}} break
    CHANNEL=chrome node scripts/play.mjs target/play {{mode}} keys
    CHANNEL=chrome node scripts/play.mjs target/play {{mode}} record

# What the game makes of movements recorded with "Record moves" on the phone.
flicks file:
    cargo run -p client --example flicks -- {{file}}

# Build against ../lightrender instead of the pinned rev (not committed).
link:
    mkdir -p .cargo
    printf '[patch."https://github.com/andrewyao/lightrender"]\nlightrender = { path = "../lightrender/crates/lightrender" }\nlightmath = { path = "../lightrender/crates/lightmath" }\nlightaudio = { path = "../lightrender/crates/lightaudio" }\n' > .cargo/config.toml

# Back to the pinned rev.
unlink:
    rm -f .cargo/config.toml
