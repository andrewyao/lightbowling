// Plays the game in one Chrome: a television, and phones whose pages are fed
// made-up movements. Needs the page and the relay served (`just serve`,
// `just relay-dev`), and playwright-core:
//
//   PLAYWRIGHT=/path/to/playwright-core node scripts/play.mjs OUT [webgpu|webgl2] [party|alone|shared|lost|keys]
//
//   party  three join and a fourth can't, they start, swing, and strike
//   alone  one plays to the end, spares and all, and again
//   shared two play by one phone, and a third by their own
//   lost   a phone reloads, then goes quiet and is skipped
//   keys   a game without a phone
//
// PAGE says where the page is.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";

const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT ?? "playwright-core");
const [out = "target/play", mode = "webgpu", part = "party"] = process.argv.slice(2);
const page = process.env.PAGE ?? "http://127.0.0.1:8080/";
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({
  channel: process.env.CHANNEL,
  args: ["--enable-unsafe-webgpu", "--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"],
});
const wrong = [];
const watch = (p, who) => {
  p.on("pageerror", (e) => wrong.push(`${who}: ${e.message}`));
  p.on("console", (m) => {
    if (m.type() === "error") wrong.push(`${who}: ${m.text()}`);
  });
};
const check = (ok, what) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${part}: ${what}`);
  if (!ok) process.exitCode = 1;
};
const finish = async () => {
  check(wrong.length === 0, `nothing went wrong on any page ${wrong.slice(0, 5).join(" | ")}`);
  console.log(`     ${part}: ${await text("perf")}`);
  // Chrome with a GPU can hang on its way out.
  await Promise.race([browser.close(), new Promise((done) => setTimeout(done, 3000))]);
  process.exit();
};

const tv = await (await browser.newContext({ viewport: { width: 1280, height: 720 } })).newPage();
watch(tv, "tv");
await tv.addInitScript((mode) => {
  if (mode === "webgl2") delete Navigator.prototype.gpu;
  const Real = window.WebSocket;
  window.WebSocket = class extends Real {
    constructor(url, ...rest) {
      super(url, ...rest);
      if (url.includes("role=game")) window.pairedAt = url;
    }
  };
}, mode);
await tv.goto(`${page}?perf`);
const state = () => tv.evaluate(() => document.body.dataset.state);
const text = (id) => tv.evaluate((id) => document.getElementById(id).textContent, id);
const wait = (ms) => tv.waitForTimeout(ms);
const until = async (done, secs) => {
  for (const end = Date.now() + secs * 1000; Date.now() < end;) {
    if (await done()) return true;
    await wait(60);
  }
  return false;
};
const is = (want, secs) => until(async () => (await state()) === want, secs);
const shoot = (name, of = tv) => of.screenshot({ path: `${out}/${mode}-${part}-${name}.png` });
// The marks on the score sheet, a row for each player.
const sheet = () =>
  tv.evaluate(() =>
    [...document.querySelectorAll("#sheet tr")].map((row) =>
      [...row.querySelectorAll("span")].map((s) => s.textContent),
    ),
  );

check(await is("menu", 25), "the lobby comes up with a code to scan");
await tv.waitForFunction(() => window.pairedAt);
const room = await tv.evaluate(() => new URL(window.pairedAt).pathname.split("/").pop());
await tv.keyboard.press("Shift");

if (part === "keys") {
  await tv.click("#five");
  await tv.click('[data-do="keys"]');
  check(await is("play", 4), "the keyboard button starts it");
  check((await sheet())[0].length === 5, "with the five frames chosen");
  const aim = async (key, ms) => {
    await tv.keyboard.down(key);
    await wait(ms);
    await tv.keyboard.up(key);
  };
  const ready = async () => (await text("line")).startsWith("Arrows aim");
  let shot = false;
  const bowl = async (i) => {
    if (!(await until(ready, 14))) return false;
    await aim(i % 2 ? "ArrowLeft" : "ArrowRight", 80 + 25 * i);
    if (i % 3 === 2) await aim("KeyE", 400);
    if (!shot) await shoot("1-aimed");
    shot = true;
    await aim("Space", 700);
    return true;
  };
  for (let i = 0; i < 12 && (await state()) !== "over"; i++) {
    if (await bowl(i)) await until(async () => !(await ready()), 2);
    await until(async () => (await ready()) || (await state()) === "over", 16);
  }
  check(await is("over", 10), `the arrows, E and Space bowl it to the end (${await text("title")}; ${JSON.stringify(await sheet())})`);
  await shoot("2-over");
  await tv.keyboard.press("Enter");
  check((await is("play", 3)) && (await sheet())[0].every((m) => m === ""), "Enter plays again from nothing");
  await tv.keyboard.press("Escape");
  check(await is("menu", 3), "Escape leaves");
  await finish();
}

// A hand that swings a phone: turned `round` to the right of the screen, its
// top `up`, and its wrist clockwise, in radians.
const holding = () => {
  // A page with no address has no sensors.
  if (!window.DeviceMotionEvent) return;
  const hand = (window.hand = { round: 0, swing: null });
  let at = 0;
  const ease = (t) => ((t = Math.max(0, Math.min(1, t))), t * t * (3 - 2 * t));
  setInterval(() => {
    at += (hand.round - at) * 0.1;
    let up = 0.15;
    let wrist = 0;
    if (hand.swing) {
      const { began, back = 1.5, secs = 0.4, turn = 0 } = hand.swing;
      const t = (performance.now() - began) / 1000;
      const through = ease((t - 0.62) / secs);
      up += -back * ease(t / 0.6) + (back + 0.9) * through - 0.9 * ease((t - 0.75 - secs) / 0.5);
      wrist = turn * through;
      if (t > 1.5 + secs) hand.swing = null;
    }
    const degrees = 180 / Math.PI;
    dispatchEvent(new DeviceOrientationEvent("deviceorientation", {
      alpha: (((-at * degrees - 170) % 360) + 360) % 360,
      beta: up * degrees,
      gamma: wrist * degrees,
    }));
  }, 1000 / 60);
};
const connect = async (name, hand = "right") => {
  const size = { viewport: { width: 390, height: 760 }, hasTouch: true, isMobile: true };
  const p = await (await browser.newContext(size)).newPage();
  watch(p, name);
  await p.addInitScript(holding);
  await join(p, name, hand);
  return p;
};
const join = async (p, name, hand) => {
  await p.goto(`${page}ball.html#room=${room}`);
  await p.fill("#name", name);
  await p.click(`#join label:has([value="${hand}"])`);
  if (part === "party") await shoot("0-join", p);
  await p.click("#join button");
  // Whoever is turned away is taught nothing.
  await until(async () => (await p.isVisible("#steps")) || (await says(p)).includes("full"), 8);
  if (await p.isVisible("#steps")) await learn(p, name === "Ana" || hand === "left" ? hand : null);
};
// Reads how to bowl, to the end, with a picture of each step if they are to
// be `shot`.
const learn = async (p, shot) => {
  for (let n = 1; n <= 3; n++) {
    if (shot) await shoot(`0-step-${n}-${shot}`, p);
    await p.click("#next");
  }
};
const says = (p) => p.evaluate(() => document.getElementById("say").textContent);
const hears = (p, want, secs = 8) => until(async () => (await says(p)).includes(want), secs);
const has = (p, button) => p.locator(`#buttons [data-do="${button}"]`).count();
const swing = (p, how = {}) =>
  p.evaluate((how) => { window.hand.swing = { began: performance.now(), ...how }; }, how);
const ready = (p, secs = 16) => hears(p, "Swing!", secs);
const bowl = async (p, round, how) => {
  if (!(await ready(p))) return false;
  await p.evaluate((round) => { window.hand.round = round; }, round);
  await wait(1100);
  await swing(p, how);
  return hears(p, "Rolling", 3);
};

const ana = await connect("Ana");
check(await hears(ana, "You're in"), "the first phone joins by name");
if (part === "alone") {
  await ana.click('[data-do="five"]');
  await ana.click('[data-do="start"]');
  check(await is("play", 4), "Start starts it");
  const end = Date.now() + 130_000;
  let balls = 0;
  let spared = false;
  while ((await state()) !== "over" && Date.now() < end) {
    if ((await says(ana)) === "Swing!") {
      balls += (await bowl(ana, 0.06 - 0.02 * (balls % 5), { turn: balls % 2 ? 0.7 : 0 })) ? 1 : 0;
    }
    if (!spared && (await says(ana)) === "Spare!" && (await state()) === "party") {
      spared = true;
      await wait(300);
      await shoot("1-spare");
    }
    await wait(100);
  }
  // The last ball may still be being celebrated.
  const over = await is("over", 15);
  const marks = (await sheet())[0];
  check(over, `bowls to the end (${balls} balls; ${await text("title")}; ${JSON.stringify(marks)})`);
  check(spared === marks.join().includes("/"), `a spare is celebrated if there is one (${spared})`);
  await shoot("2-over");
  await shoot("2-over-phone", ana);
  await ana.click('[data-do="again"]');
  check((await is("play", 3)) && (await sheet()).flat().every((m) => m === ""), "Play again starts from nothing");
  await finish();
}

if (part === "shared") {
  const add = async (name) => {
    await ana.click('[data-do="add"]');
    await ana.fill("#other", name);
    await ana.click('#add label:has([value="left"])');
    await ana.click("#add button:not(.quiet)");
    check((await ana.getAttribute("#steps", "data-hand")) === "left", "and shown how to bowl with their own arm");
    await learn(ana);
  };
  const seats = (want) => until(async () => (await text("seats")) === want, 5);
  await add("Oops");
  check(await seats("AnaOops"), "another player is added to the phone");
  await ana.click('[data-do="remove 1"]');
  check(await seats("Ana"), "and taken off it");
  await add("<i>Kim</i>");
  check(await seats("Ana<i>Kim</i>"), "and another added, their name as it was typed");

  await ana.click('[data-do="add"]');
  await ana.fill("#other", "Late");
  const ben = await connect("Ben");
  check(await seats("Ana<i>Kim</i>Ben"), "a phone of their own is the third player's");
  check(await until(async () => !(await ana.isVisible("#add")) && !(await has(ana, "add")), 3), "when there is no room for a fourth");
  check(!(await has(ben, "bumpers 1")) && !(await has(ben, "remove 1")), "a phone has no say over another's players");

  await ana.reload();
  check((await ana.inputValue("#name")) === "Ana", "a page loaded again knows whose phone it is");
  await ana.click("#join button");
  check((await hears(ana, "You're in")) && (await seats("Ana<i>Kim</i>Ben")), "and both have their seats back");
  await shoot("1-lobby");
  await shoot("1-lobby-phone", ana);
  await ana.click('[data-do="ten"]');
  await tv.waitForSelector('#ten[aria-pressed="true"]', { timeout: 5000 });
  await ana.click('[data-do="start"]');

  // Three players and ten frames make the largest score sheet.
  const clear = () => tv.evaluate(() => {
    const [a, b] = ["#stance svg", "#sheet"].map((s) => document.querySelector(s).getBoundingClientRect());
    return a.height > 0 && (a.top >= b.bottom || a.left >= b.right || a.right <= b.left);
  });
  const passed = async (to) => (await hears(ana, `${to}'s turn`, 25)) && (await has(ana, "mine")) === 1;
  const blank = async (row) => (await sheet())[row].every((m) => m === "");
  // One player's frame: a ball or two, until the turn has gone on.
  const frame = async (p, row, nth, round) => {
    const done = async () => /[X/–]$|^\S \S$/.test((await sheet())[row][nth]);
    check((await ready(p)) && (await clear()), "how to stand is shown clear of the score sheet");
    await shoot(`2-stance-${row}`);
    for (let ball = 0; ball < 2 && !(await done()); ball++) {
      if (!(await bowl(p, round))) return false;
      await until(async () => (await done()) || (await says(p)) === "Swing!", 16);
      if ((await says(p)) === "Swing!") check(!(await has(p, "mine")), "a second ball needs no passing");
    }
    return done();
  };

  check(await passed("Ana"), "it is asked who has the phone first");
  await swing(ana);
  await wait(2600);
  check((await state()) === "play" && (await blank(0)), "and a swing before that is no ball");
  await ana.click('[data-do="mine"]');
  check((await frame(ana, 0, 0, 0.05)) && (await blank(1)), "Ana bowls, in their own row");

  check(await passed("<i>Kim</i>"), "then the phone is to be passed to Kim");
  await swing(ana);
  await wait(2600);
  check(await blank(1), "whose swing counts for nothing until they take it");
  await ana.click('[data-do="bumpers 1"]');
  await wait(1200);
  await shoot("2-passed");
  await shoot("2-passed-phone", ana);
  await ana.click('[data-do="mine"]');
  check(await frame(ana, 1, 0, 0.45), "Kim bowls");
  const wide = (await sheet())[1][0];
  check(!wide.startsWith("–"), `with the bumpers they asked for as it was passed (${wide})`);

  check(await frame(ben, 2, 0, 0.05), "Ben, on their own phone, is asked nothing");
  check(await passed("Ana"), "and it goes back to Ana");
  console.log(`     ${part}: ${JSON.stringify(await sheet())}`);
  await finish();
}

const ben = await connect("Ben", "left");
check(await hears(ben, "You're in"), "and the second");

if (part === "lost") {
  await ana.click('[data-do="ten"]');
  await ana.click('[data-do="start"]');
  check(await is("play", 4), "Start starts it");
  check(await bowl(ana, 0.05), "a swing bowls");
  check((await hears(ben, "Ana is bowling", 1)) && !(await has(ben, "skip")), "and Ben waits");

  await ana.reload();
  check((await ana.inputValue("#name")) === "Ana", "a page loaded again knows its name");
  await ana.click("#join button");
  check(await until(async () => /pin|Strike|Rolling|Swing|Your turn|Hold|bowling/.test(await says(ana)), 6), "and has its seat back");
  check((await sheet()).length === 2, "with nobody else seated");

  // Ana goes for good, whoever's turn it is.
  await ana.goto("about:blank");
  check(await until(async () => {
    if ((await says(ben)) === "Swing!") await bowl(ben, 0.05);
    return (await has(ben, "skip")) > 0;
  }, 45), "Ben may skip a bowler gone quiet");
  await shoot("1-quiet");
  await ben.click('[data-do="skip"]');
  check(await until(async () => (await sheet())[0].includes("– –") || (await sheet())[0].some((m) => m.endsWith("–")), 3), "whose frame is marked as missed");
  check(await ready(ben), "and it is Ben's turn");
  await ben.click('[data-do="lobby"]');
  await wait(300);
  check((await state()) === "play", "one tap of End game ends nothing");
  await ben.click('[data-do="lobby"]');
  check(await is("menu", 3), "a second goes back to the lobby");
  check(await until(async () => (await text("seats")) === "Ben", 5), "where Ana's seat is free");
  check(await until(async () => (await has(ben, "ten")) > 0, 5), "and Ben chooses the length now");
  await finish();
}

const cy = await connect("<b>Cy</b>");
check(await hears(cy, "You're in"), "and the third");
const di = await connect("Di");
check(await hears(di, "full"), "a fourth is told it is full");
check((await text("seats")) === "AnaBen<b>Cy</b>", "names are shown as they were typed");
check((await has(ana, "five")) && !(await has(ben, "five")), "only the first chooses the length");
await cy.click('[data-do="bumpers 2"]');
await tv.waitForSelector('#seats li[data-place="2"][data-bumpers="true"]', { timeout: 5000 });
check((await tv.locator('#seats li[data-bumpers="true"]').count()) === 1, "bumpers are up for whoever asks, and nobody else");
await shoot("1-lobby");
await shoot("1-lobby-phone", ana);
await ana.click('[data-do="ten"]');
await ana.click('[data-do="five"]');
// Two phones' taps may cross on the way.
await tv.waitForSelector('#five[aria-pressed="true"]', { timeout: 5000 });
await ben.click('[data-do="start"]');
check((await is("play", 4)) && (await sheet())[0].length === 5, "anyone starts it, at the length chosen");

await swing(ben);
await wait(2600);
check((await sheet()).flat().every((m) => m === ""), "a swing out of turn does nothing");
check(await ready(ana), "Ana's line comes ready");
await shoot("2-ready");
await shoot("2-ready-phone", ana);
check(await tv.isVisible("#stance"), "the screen shows Ana how to stand");

const players = [ana, ben, cy];
const seen = { strike: false, spare: false };
let bowled = 0;
let tried = 0;
const end = Date.now() + 75_000;
while (Date.now() < end && (await state()) !== "over" && !(seen.strike && seen.spare && bowled > 5)) {
  for (const p of players) {
    if ((await says(p)) !== "Swing!") continue;
    tried += 1;
    const first = (await sheet())[players.indexOf(p)][0] === "";
    if ((await tv.isVisible("#stance")) !== first) wrong.push(`how to stand was ${first ? "not " : ""}shown on ball ${tried}`);
    if (p === ben && first) {
      check((await tv.getAttribute("body", "data-hand")) === "left" && (await says(p)) === "Swing!", "Ben bowls with the left");
      await shoot("2-left");
      await shoot("2-left-phone", ben);
    }
    const rounds = [0.05, 0.062, 0.04, 0.0, 0.055, -0.05, 0.07, -0.062];
    if (await bowl(p, p === cy ? 0.45 : rounds[tried % rounds.length], { turn: tried % 4 === 3 ? 0.6 : 0 })) bowled += 1;
    if (bowled === 1) await shoot("3-rolling");
    if (p === cy) await shoot("3-bumpers");
  }
  if ((await state()) === "party") {
    const which = /Spare/.test((await Promise.all(players.map(says))).join()) ? "spare" : "strike";
    if (!seen[which]) {
      seen[which] = true;
      await wait(500);
      await shoot(`4-${which}`);
    }
  }
  await wait(80);
}
check(bowled === tried && bowled > 4, `${bowled} of ${tried} swings bowled, one ball each`);
const wide = (await sheet())[2].join("");
check(wide !== "" && !wide.startsWith("–"), `aimed at the gutter, bumpers bring it to the pins (${wide})`);
check(seen.strike, "a strike is celebrated");
console.log(`     ${part}: a spare ${seen.spare ? "was" : "never came to be"} celebrated; ${JSON.stringify(await sheet())}`);
await shoot("5-sheet");
await finish();
