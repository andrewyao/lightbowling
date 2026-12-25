# Hold still, then swing

You are standing in front of the television with your phone in your palm, its top toward the screen. You hold it there for half a second. An arrow on the lane gets brighter. You draw your arm back, bring it through, turn your wrist a little to the left, and a pink ball curves into the pins.

That is Light Bowling. One to three people scan a code, type a name and swing, and their phones are the balls. This post is about the part between the arm and the ball: how a stream of angles becomes a throw, and how much rests on the half second when nothing moves.

![The interactive explainer: swing controls on the left, the arm and its speed in the middle, and a ball hooking into the pins on the right](explainer.png)

There is an interactive version in [explainer.html](explainer.html). GitHub shows that file as source, so download it and open it in a browser. It runs the game's own swing rules, ported from Rust.

## The phone doesn't know where the television is

A phone can say which way it points. It can't say where the screen is, and bowling needs a direction to call straight. So when a turn begins, the game waits. Once the phone has turned [slower than 0.55 radians a second](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L53 "const STILL: f32") for [half a second](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L57 "const SETTLES: f64"), whatever way it points becomes straight down the lane:

```rust
if self.still.is_some_and(|s| p.at - s >= SETTLES) {
    self.straight = round;
    self.level = p.up();
```

A radian is about 57 degrees. After that, small movements steer the line, and once the line has been steady for another 0.3 seconds a swing will bowl.

The explainer takes that wait away to measure what it is worth. It has 41 made-up bowlers. Each starts with the phone turned away from the screen, by up to 40 degrees to either side, stays there for 0.2 seconds, comes round, holds still and swings straight without looking at the arrow. With the game's rule they miss the middle by 0.5 cm on average. With no wait, they miss by 61.5 cm and 26 of the 41 balls leave the lane. The game had taken straight from the phone before it came round.

Then I made the bowlers look away for longer. At 0.6 seconds the game's own rule does as badly as no rule at all, and 26 balls leave the lane again. The half second never checks that the phone faces the screen. It trusts that anyone who holds still for that long means it. After that, the arrow on the lane is what tells a bowler that the line is wrong.

## In the middle of a swing, the compass is useless

In an underarm swing the phone points at the floor and past it. There, a compass bearing means little. So once [a swing has begun](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L400 "if tipped < TIPPED && swings.abs() < SWINGS {"), the code stops asking which way the phone points. It follows how the phone turned from one reading to the next, about two axes. One runs across the bowler and measures the swing. The other runs along the phone and measures the wrist.

The ball leaves when the arm [slows to 72% of its fastest](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L81 "const SLOWS: f32"), or has come well past level. By then three numbers are known: a direction, a power and a spin. The direction comes from the line as it was [0.12 seconds before the swing showed](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L69 "const BEFORE: f64"), since the arm has already begun to pull it round by the time a swing is noticed.

Power has a low ceiling on purpose. The comment beside the constant says why: [nobody should have to swing hard enough to lose hold of the phone](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L73 "fastest, in radians a second. An arm let fall"). An arm that simply drops from level comes through at about 5.5 radians a second, and full power is 6.2.

## Two kinds of straight

The latest change lets you swing to one side to send the ball that way. That needs a rule for what counts as one side. Some people aim with their whole body and swing along the line. Others turn only the phone, and still swing straight at the screen. Both have swung true.

The rule measures the swing against both, and only counts what goes past the two of them:

```rust
let line = past(self.across);
let straight = past(Quat::from_rotation_z(self.round) * self.across);
line.min(straight).max(0.0) + line.max(straight).min(0.0)
```

If the swing passes both on the right, the smaller amount counts. If it lands between them, [nothing does](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/phone.rs#L147 "/// has any swing between: only what goes past both counts.").

## Real pins, and a ball that cheats

The pins are solid bodies in [Rapier](https://rapier.rs), a physics library, stepped [240 times a second](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/game/src/lane.rs#L61 "const STEP: f32 = 1.0 / 240.0;"). The ball is a body too, but its hook is not real. It skids first and hooks later, as a real one does on oil. Here friction can't steer the ball at all. A sideways push does it. There is none for the first 5 metres, and it builds up until 10. It grows with the square of the speed:

```rust
self.throw.spin * CURVE * bite(at.z) * self.throw.speed().powi(2)
```

A ball at twice the speed spends half the time on the lane, so the square makes the curve the same shape at any speed. You can learn it.

I ported the ball's path to the explainer and left the pins alone. Instead I ran 9,045 throws through the real crate and stored what fell. The page shows the stored throw nearest to yours. I checked that shortcut on 500 random throws: it gave the right count 55% of the time, and was within one pin 88% of the time. Pins are that touchy about the line.

## Several phones, one lane

Every phone opens a socket to a room on a small Cloudflare relay, and so does the television. All of the phones reach the game down that one socket, so the relay [puts the sender's id in front](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/relay/src/index.js#L112 "this.send(\"game\", `${tag}:${message}`);") of each message. The game answers with an id, or a star for everyone. The relay never decides who may play.

When a phone and the television share a network, they also open a direct channel, and the readings skip the relay.

Only the bowler's phone is told to [report how it moves](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/say.rs#L309 "moves: matches!(g.phase, Phase::Aiming),"). That also made sharing a phone simple. A seat is a name and a phone's id, and two seats may have the same id. When the next player shares the phone, it goes quiet and shows a button instead. Nothing it does can bowl a ball [until they tap that they have it](https://github.com/andrewyao/lightbowling/blob/ebc3acf3b92a247c03747efd530f445a9380e7a2/crates/client/src/lobby.rs#L69 "pub fn awaits_phone(&self, place: usize) -> bool {").

## My learnings

- **Ask people for what the sensors can't know.** No reading says where the television is. Half a second of holding still does, as long as the player understands what it is for.
- **Test a safeguard past the case it was made for.** The wait works for a glance away of 0.2 seconds and fails at 0.6. It stops crooked throws only up to about its own length.
- **Show the line before the swing.** The arrow covers what the wait can't, because a wrong line is visible while there is still time to steer.
- **When a reading stops meaning anything, measure something else.** Following turns from one reading to the next works at the angles where a compass bearing does not.
- **Allow every correct way to do a thing.** Measuring against both the line and straight ahead means nobody is told they aim the wrong way.
- **Pick physics people can learn.** A small change of line can change which pins fall. The hook is under the player's control, so it does the same thing every time.
