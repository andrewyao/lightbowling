# Every gate a commit must pass.
[parallel]
check: fmt test clippy clippy-wasm web

fmt:
    cargo fmt --check

test:
    cargo test --workspace --profile quick

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

clippy-wasm:
    cargo clippy -p client --target wasm32-unknown-unknown --target-dir target/wasm -- -D warnings

web:
    cd crates/client && trunk build --dist ../../target/web

# Play it at http://127.0.0.1:8080
[parallel]
serve: watch page

# Builds it again whenever its source changes.
watch:
    cd crates/client && trunk watch --release

page:
    node scripts/serve.mjs 8080

# The pairing relay for bowling with phones, deployed to Cloudflare.
relay:
    cd relay && npx --yes wrangler@4 deploy

# The relay, on this machine: `just serve` passes the phones on to it.
relay-dev:
    cd relay && npx --yes wrangler@4 dev --ip 127.0.0.1 --port 8787

# Headless PNGs of the game in each of its states.
scenes out="target/scenes" quality="high":
    cargo run --profile quick -p client --example scenes -- {{out}} {{quality}}

# How often made-up bowlers strike, to tune the lane and the pins by.
tally:
    cargo run --profile quick -p game --example tally

# Plays the served page through in Chrome, a television and three phones.
# Needs `just serve`, `just relay-dev`, and PLAYWRIGHT set to a
# playwright-core.
[parallel]
play mode="webgpu": (play-part mode "party") (play-part mode "alone") (play-part mode "shared") (play-part mode "lost") (play-part mode "keys")

play-part mode part:
    CHANNEL=chrome node scripts/play.mjs target/play {{mode}} {{part}}

# What the game makes of movements recorded with "Record moves" on the phone.
swings file:
    cargo run -p client --example swings -- {{file}}

# Build against ../lightrender instead of the pinned rev (not committed).
link:
    mkdir -p .cargo
    printf '[patch."https://github.com/andrewyao/lightrender"]\nlightrender = { path = "../lightrender/crates/lightrender" }\nlightmath = { path = "../lightrender/crates/lightmath" }\nlightaudio = { path = "../lightrender/crates/lightaudio" }\n' > .cargo/config.toml

# Back to the pinned rev.
unlink:
    rm -f .cargo/config.toml
