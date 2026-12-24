# Wake of the Titan

Two against two on a small island, about four minutes a match, made for phones. Push the Titan into the other team's
crystal. Play at https://wake-of-the-titan.henare.dev, with bots or with friends.

- **One thumb.** Drag to walk, let go to attack, flick or tap to use the skill, gold button for the ultimate. On a
  computer: WASD, click or Space, E, and 1 to 3 for upgrades.
- **No game server.** Public [Nostr](https://nostr.com) relays introduce the phones to each other, and after that they
  connect directly with WebRTC. Some mobile networks block direct connections; Wi-Fi nearly always works. Players in a
  room can see each other's IP address.

## How it works

| Where | What |
| --- | --- |
| `sim/src/sim.rs`, `heroes.rs`, `map.rs` | The rules: 20 ticks a second, whole numbers only, one seeded source of chance |
| `sim/src/bot.rs` | Bots. They are part of the rules, so every phone works out the same moves |
| `sim/src/net.rs` | Keeps phones in step. One leads and numbers everyone's inputs; all play the same frames |
| `src/world.rs`, `creatures.rs`, `shapes.rs` | Every model, made in code from flat triangles. There are no art files |
| `src/look/` | Shaders: one low sun, violet sky light, painted-on lamp light |
| `src/game.rs`, `sparks.rs` | Turns the state of a match into animation, particles and numbers for the page |
| `web/` | The page: menus, touch controls, rooms, and sound made from tones and noise |

When a phone leaves or locks, a bot plays its hero. When it comes back it gets the list of all inputs so far and plays
them at full speed until it has caught up. If the leader leaves, the next phone carries on from the longest list.

`sim` must stay deterministic: no floating-point numbers, no hash maps, no clock.

The page lowers the picture quality by itself when frames take too long. `?quality=0`, `1` or `2` sets it by hand.

## Development

Needs [Rust](https://rustup.rs) and [Trunk](https://trunkrs.dev).

```sh
trunk serve                          # play it at localhost:8080
cargo test -p sim -- --nocapture     # rules, bots, balance and lost connections
trunk build && node tests/touch.cjs  # thumb controls, needs Playwright
node tests/loading.cjs               # starts however slowly each file arrives; try it on a release build too
node tests/rooms.cjs local           # a match between two pages
node tests/rooms.cjs real            # the same through the public relays
```

The balance test plays 432 matches between bots and prints how often each hero wins.
