# lightfishing

First-person sea fishing in a browser, on a television, with an iPhone as the
rod. Rust to WebAssembly, drawn by [lightrender](https://github.com/andrewyao/lightrender)
over WebGPU, or WebGL2 where there is none.

## Play

Open the page on the television, scan the code with the iPhone, allow motion,
point the phone at the screen and tap **Aim**, then **Go fishing**.

| Move the phone | Before a cast | With a fish on |
| --- | --- | --- |
| Flick forward | Casts, farther the harder | Gives line: less force, but it swims off |
| Flick toward you | | Pulls the fish up, with a jolt of force |
| Point left and right | Aims the cast | Follows the fish, which tires it |
| Circles | Reels in, once cast | Draws the line in slowly |

Bring the fish to the surface to land it. Past the rod's breaking force, the
line goes and the fish with it. Turn the iPhone's ringer on: a web page can't
make an iPhone buzz, so bites and strain are heard.

Without a phone, click **Play with a keyboard** or press K: arrows or WASD to point, pull (down) and give or cast (up),
Space to reel, 1 to 3 for a rod, Escape to pause, Enter to go on.

Quality adapts to frame rate. To lock it, use `?quality=low` (540p),
`medium` (810p), `high` (1080p), or `ultra` (1440p). These are pixel
budgets for a 16:9 screen. High and Ultra share the same ocean detail.
Use `?perf&quality=high` to see median FPS, 95th-percentile frame time,
resolution and triangle count. Compare with `?perf&quality=ultra` on the
same screen to isolate the effect of resolution.

## Build

Needs Rust, the `wasm32-unknown-unknown` target, [trunk](https://trunkrs.dev),
[just](https://just.systems), and Node for the relay.

```sh
just check      # everything a commit must pass
just serve      # http://127.0.0.1:8080
just relay-dev  # the pairing relay, in another terminal
```

`just link` builds against a checkout of ../lightrender instead of the pinned
one, and `just unlink` goes back.

Then open `http://127.0.0.1:8080/?relay=ws://127.0.0.1:8787/pair/`. A real
iPhone only gives its motion to an `https` page, so it needs the deployed site
or a tunnel.

- `just scenes` draws every state of the game to PNGs.
- `just tally` has made-up anglers fight each fish on each rod, for balance.
- `just play` plays the built page in two Chromes, one of them the phone.
- `just flicks FILE` replays what **Record moves** on the phone saved, to tune
  the gestures in `crates/client/src/phone.rs`.

## Layout

- `crates/game`: the rules, with no drawing or browser.
- `crates/art`: the models, baked by `scripts/bake-models.sh` with Blender.
- `crates/client`: the scene, the phone's gestures, the television's page
  (`index.html`) and the phone's (`rod.html`).
- `relay/`: the Cloudflare worker that pairs them.

## Deploy

`just relay` deploys the relay. `scripts/deploy-web.sh` builds the page into
the andrewyao.app checkout, to be committed and pushed there.
