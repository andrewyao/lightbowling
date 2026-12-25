# Light Bowling

First-person bowling on a big screen, with phones as the balls. One to three
people scan a code, type a name, and swing.

## Play

1. Open the game on the television. Each player scans the code, types a name,
   says which arm they bowl with, and taps **Join**. The phone then shows how to
   bowl in three pictures. **How to bowl** in the lobby shows them again.
2. The first to join picks 5 or 10 frames. Anyone taps **Start**.
3. On your turn, stand as if in the middle of the lane. Hold your arm straight
   and the phone flat in your palm, its top pointing at the centre pin. Hold it
   still for half a second: that way is now dead centre.
4. Point left or right of dead centre to bowl at an angle. The arrow on the lane
   follows. When it brightens, the line is ready.
5. Swing underarm to bowl along that line, or swing to the left or right of
   it to send the ball that way. A faster swing is a faster ball, but
   a middling one is already the fastest. **Keep a firm grip.**
6. Turn your wrist as you swing to spin the ball. A spinning ball skids straight
   at first, then hooks: clockwise goes right. Good right-handed players aim a
   little right and turn the wrist left, so that it curves back into the pins.
   Left-handers do the opposite.

**Sharing a phone:** once joined, tap **Add a player to this phone** and type
their name and choose their arm. On each turn the phone says who to pass it to,
and takes no notice of how it moves until they tap that they have it. There are
still three players at most, on however many phones.

**Bumpers**, on a player's phone, puts up rails when it is their turn, so
that a child's ball never ends in the gutter while the others play as usual. It
can be switched in the lobby, while somebody else bowls, or as a shared phone is
passed on.

If a bowler's phone goes quiet, the others can skip them after ten seconds. A
phone that reloads the page has its place back.

Without a phone, one can play by the keys: Left and Right aim, Q and E spin,
and Space is held and let go to bowl.

## Run it

Needs Rust, [trunk](https://trunkrs.dev), Node, and
[just](https://just.systems).

    just serve       # the page, at http://127.0.0.1:8080
    just relay-dev   # the pairing relay, in another terminal

A phone's motion sensors want https, so to try it with real phones put one
https tunnel in front of port 8080, and open the tunnel's address on the
television. The relay is reached through it too.

    just check       # format, tests, lints, and the web build
    just scenes      # stills of every state, to target/scenes
    just tally       # how often made-up bowlers strike
    just play        # plays it in Chrome with three made-up phones

## Tune the swing

**Record moves**, on a phone in the lobby, asks for one movement after another
and saves them on the television as `lightbowling-moves.csv`. `just swings FILE`
says what the game makes of each. The thresholds are at the top of
`crates/client/src/phone.rs`.

## Deploy

`just relay` deploys the pairing relay to Cloudflare. `scripts/deploy-web.sh`
builds the page into a checkout of the andrewyao.app site, to be reviewed and
pushed there.

## How it is laid out

- `crates/game`: the scoring, the turns, and the lane, whose pins are real
  bodies knocked about by [Rapier](https://rapier.rs). No drawing.
- `crates/art`: the models, made by `scripts/bake-models.sh`.
- `crates/client`: the picture and the sound, which also build natively, and
  the web page round them. `phone.rs` turns a phone's readings into a throw.
- `relay`: a Cloudflare Worker that passes messages between a game and its
  phones. They talk directly instead when they share a network.
