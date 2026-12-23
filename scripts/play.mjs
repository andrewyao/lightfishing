// Plays the game in two browsers, one the television and one the phone,
// whose page is fed made-up movements. Needs the built page served, the
// relay running, and playwright-core:
//
//   PLAYWRIGHT=/path/to/playwright-core node scripts/play.mjs OUT [webgpu|webgl2] [land|break|keys|record]
//
// PAGE and RELAY say where those are.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";

const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT ?? "playwright-core");
const [out = "target/play", mode = "webgpu", part = "land"] = process.argv.slice(2);
const page = process.env.PAGE ?? "http://127.0.0.1:8080/";
const relay = process.env.RELAY ?? "ws://127.0.0.1:8787/pair/";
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
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) process.exitCode = 1;
};

const tv = await (await browser.newContext({ viewport: { width: 1280, height: 720 } })).newPage();
watch(tv, "tv");
await tv.addInitScript((mode) => {
  if (mode === "webgl2") delete Navigator.prototype.gpu;
  const Real = window.WebSocket;
  window.WebSocket = class extends Real {
    constructor(url, ...rest) {
      super(url, ...rest);
      window.pairedAt = url;
    }
  };
}, mode);
await tv.goto(`${page}?perf&relay=${encodeURIComponent(relay)}`);
const state = () => tv.evaluate(() => document.body.dataset.state);
const text = (id) => tv.evaluate((id) => document.getElementById(id).textContent, id);
const until = async (want, secs, each) => {
  for (const end = Date.now() + secs * 1000; Date.now() < end;) {
    const s = await state();
    if (want.includes(s)) return s;
    await each?.();
    await tv.waitForTimeout(60);
  }
  return state();
};
const shoot = (name) => tv.screenshot({ path: `${out}/${mode}-${part}-${name}.png` });

check((await until(["menu"], 20)) === "menu", "the menu comes up with a code to scan");
await tv.waitForFunction(() => window.pairedAt);
const room = await tv.evaluate(() => new URL(window.pairedAt).pathname.split("/").pop());
await tv.waitForTimeout(600);
await shoot("1-menu");
// A browser is silent until a key or a click.
await tv.keyboard.press("Enter");
await tv.waitForTimeout(200);
check((await text("hush")) === "", "a key lets it sound");

const track = () =>
  tv.evaluate(() => {
    const of = (id, name) => Number(document.getElementById(id).style.getPropertyValue(name) || 0);
    return {
      fish: of("track", "--fish"),
      rod: of("track", "--rod"),
      force: of("force", "--at"),
      depth: of("depth", "--at"),
    };
  });
const finish = async () => {
  check(wrong.length === 0, `nothing went wrong on either page ${wrong.slice(0, 5).join(" | ")}`);
  // Chrome with a GPU can hang on its way out.
  await Promise.race([browser.close(), new Promise((done) => setTimeout(done, 3000))]);
  process.exit();
};

if (part === "keys") {
  await tv.click('[data-do="keys"]');
  check((await until(["fishing"], 4)) === "fishing", "the keyboard button starts it");
  await tv.keyboard.press("ArrowUp");
  check((await until(["hooked"], 30)) === "hooked", "Up casts, and a fish takes it");
  await tv.keyboard.press("Escape");
  check((await until(["paused"], 2)) === "paused", "Escape pauses");
  await tv.keyboard.press("Enter");
  check((await until(["hooked"], 2)) === "hooked", "Enter goes on");
  const down = {};
  const hold = async (key, on) => {
    if (!!down[key] === on) return;
    down[key] = on;
    await tv.keyboard[on ? "down" : "up"](key);
  };
  let pulled = 0;
  const ended = await until(["landed", "broke"], 90, async () => {
    const t = await track();
    await hold("ArrowRight", t.fish - t.rod > 0.08);
    await hold("ArrowLeft", t.rod - t.fish > 0.08);
    await hold("Space", t.force < 0.62);
    if (Date.now() - pulled > 1500 && (t.force < 0.4 || t.force > 0.8)) {
      pulled = Date.now();
      await tv.keyboard.press(t.force < 0.4 ? "ArrowDown" : "ArrowUp");
    }
  });
  check(ended === "landed", `Left, Right, Space, Down and Up land it (${await text("title")}; ${await text("line")})`);
  await finish();
}

const phone = await (
  await browser.newContext({ viewport: { width: 390, height: 760 }, hasTouch: true, isMobile: true })
).newPage();
watch(phone, "phone");
await phone.addInitScript(() => {
  // Held at beta, turned to alpha, as smoothly as a hand would.
  // A page with no address, as the phone is sent to be lost, has none.
  if (!window.DeviceMotionEvent) return;
  const hand = (window.hand = { alpha: 40, beta: 32, goal: 40, circles: 0, turned: 0, flick: null });
  setInterval(() => {
    const dt = 1 / 60;
    hand.alpha += (hand.goal - hand.alpha) * 0.12;
    hand.turned += hand.circles * dt * 2 * Math.PI;
    const size = hand.circles ? 11 : 0;
    let beta = hand.beta + size * Math.sin(hand.turned);
    const alpha = hand.alpha + (size * Math.cos(hand.turned)) / Math.cos((hand.beta * Math.PI) / 180);
    if (hand.flick) {
      const t = (hand.flick.t += dt);
      const over = 0.13;
      const back = 0.7;
      const s = t < over ? t / over : Math.max(0, 1 - (t - over) / back);
      beta += hand.flick.by * s * s * (3 - 2 * s);
      if (t > over + back) hand.flick = null;
    }
    dispatchEvent(new DeviceMotionEvent("devicemotion", { acceleration: { x: 0, y: 0, z: 0 }, interval: 16 }));
    dispatchEvent(new DeviceOrientationEvent("deviceorientation", { alpha: (alpha + 360) % 360, beta, gamma: 0 }));
  }, 1000 / 60);
});
const rod = `${page}rod.html#room=${room}&relay=${encodeURIComponent(relay)}`;
const hand = (to) => phone.evaluate((to) => Object.assign(window.hand, to), to);
const flick = (by) => hand({ flick: { t: 0, by }, circles: 0 });
const pair = async () => {
  await phone.goto(rod);
  await phone.click("#allow");
  await phone.waitForSelector("#aim:not(.hidden)", { timeout: 8000 });
  await phone.waitForTimeout(400);
  await phone.click("#aim");
  await phone.waitForSelector("#start:not(.hidden)", { timeout: 8000 });
};
await pair();
check(true, "the phone pairs and aims");
await phone.screenshot({ path: `${out}/${mode}-${part}-phone-start.png` });
if (part === "record") {
  const saved = tv.waitForEvent("download", { timeout: 100000 });
  await phone.click("#record");
  check((await until(["record"], 3)) === "record", "Record moves asks for each movement");
  let last = "";
  let done = false;
  const act = (async () => {
    while (!done) {
      const asked = `${await text("title")}/${await text("line")}`;
      const fresh = asked !== last;
      last = asked;
      if (fresh) {
        const circles = asked.startsWith("Reel") ? (asked.includes("faster") ? 1.8 : 1) : 0;
        await hand({ circles, goal: 40 });
        await tv.waitForTimeout(700);
        if (/^(Cast|Give)/.test(asked)) await flick(-48);
        if (asked.startsWith("Pull")) await flick(46);
      }
      if (/point left|side to side/.test(asked)) await hand({ goal: Math.sin(Date.now() / 800) > 0 ? 60 : 20 });
      await tv.waitForTimeout(80);
    }
  })();
  await (await saved).saveAs(`${out}/moves.csv`);
  done = true;
  await act;
  check(true, "and saves them");
  await finish();
}
// The lightest rod, for the line that is to break.
if (part === "break") await phone.click('[data-rod="0"]');
await phone.click("#start");
check((await until(["fishing"], 4)) === "fishing", "Go fishing starts it");

const cast = async () => {
  await phone.waitForTimeout(900);
  await flick(-48);
  for (let i = 0; i < 80; i++) {
    if ((await text("line")).startsWith("Wait for a bite") || (await state()) === "hooked") return true;
    await tv.waitForTimeout(50);
  }
  return false;
};
check(await cast(), "a flick forward casts");
await shoot("2-waiting");
check((await until(["hooked"], 25)) === "hooked", "a fish takes it");
await tv.waitForTimeout(500);
await shoot("3-hooked");
await phone.screenshot({ path: `${out}/${mode}-${part}-phone-hooked.png` });

if (part === "land") {
  let pulled = 0;
  let reeled = false;
  let gap = [];
  let shot = false;
  const fish = async () => {
    const t = await track();
    gap.push(Math.abs(t.fish - t.rod));
    await hand({ goal: 40 - (t.fish * 0.95 * 57.3) / 1.35 });
    const flicking = await phone.evaluate(() => !!window.hand.flick);
    if (!flicking) {
      if (t.force < 0.4 && Date.now() - pulled > 2200) {
        pulled = Date.now();
        await flick(46);
      } else {
        await hand({ circles: t.force < 0.62 ? 1.3 : 0 });
        reeled ||= t.force < 0.62;
      }
    }
    if (!shot && t.depth < 0.08) {
      shot = true;
      await shoot("4-near");
    }
  };
  const ended = await until(["landed", "broke"], 90, fish);
  check(
    ended === "landed",
    `followed, reeled and pulled, it is landed (${ended}: ${await text("title")}; ${await text("line")})`,
  );
  gap.sort((a, b) => a - b);
  console.log(`     the rod was off the fish by ${gap[gap.length >> 1]?.toFixed(2)} at the middle, of 2 across`);
  await hand({ circles: 0, goal: 40 });
  await tv.waitForTimeout(2600);
  await shoot("5-landed");
  await phone.screenshot({ path: `${out}/${mode}-${part}-phone-landed.png` });

  await phone.click("#again");
  await phone.waitForTimeout(400);
  await phone.click('[data-rod="0"]');
  check((await until(["fishing"], 4)) === "fishing" && (await cast()), "Cast again goes round again, with another rod");
  check((await text("rod")).startsWith("Light"), "the rod chosen on the phone is the one in hand");
} else {
  await phone.goto("about:blank");
  check((await until(["paused"], 6)) === "paused", "a lost phone pauses the game");
  await shoot("6-paused");
  await pair();
  await phone.click("#start");
  check((await until(["hooked"], 5)) === "hooked", "the phone comes back to the same fish");
  await hand({ goal: 95 });
  const wrench = async () => {
    if (!(await phone.evaluate(() => !!window.hand.flick))) await flick(60);
  };
  let broke = await until(["landed", "broke"], 30, wrench);
  // A mackerel is too small to break it.
  for (let i = 0; i < 3 && broke !== "broke"; i++) {
    console.log(`     that was only a ${await text("title")}: again`);
    await hand({ goal: 40 });
    await phone.click("#again");
    await cast();
    await until(["hooked"], 25);
    await hand({ goal: 95 });
    broke = await until(["landed", "broke"], 30, wrench);
  }
  check(broke === "broke", `pointed away and pulled at, the line breaks (${await text("line")})`);
  await tv.waitForTimeout(700);
  await shoot("7-broke");
}
console.log(`     ${await text("perf")}`);
await finish();
