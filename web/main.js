import { HEROES, ICONS, UPGRADES } from "./text.js";
import { ULT, AUTO, controls } from "./controls.js";
import { Lobby, cleanCode, newCode } from "./lobby.js";
import * as sound from "./sound.js";

const $ = (id) => document.getElementById(id);
const KEEP = "shove-the-tortoise/";
const names = Object.keys(HEROES);
const icon = (d) => `<path d="${d}"/>`;

let game;
let lobby = null;
let hero = names.includes(localStorage.getItem(KEEP + "hero")) ? localStorage.getItem(KEEP + "hero") : "Ember";
let view = "menu";
let level = 1;

const order = (o) => {
  const wrong = game.order(JSON.stringify(o));
  if (wrong) console.error(wrong, o);
};

// ---- screens ----

function show(name) {
  view = name;
  for (const id of ["menu", "room", "hud", "end"]) $(id).hidden = id !== name;
  if (name !== "hud") thumb.stop();
}

function heroPicker(box, group) {
  for (const name of names) {
    const label = document.createElement("label");
    label.className = "pick";
    label.style.setProperty("--hero", HEROES[name].color);
    label.innerHTML = `<input type="radio" name="${group}" value="${name}">${name}`;
    box.append(label);
  }
  box.addEventListener("change", (e) => {
    sound.play("button");
    chooseHero(e.target.value);
  });
}

function chooseHero(name) {
  hero = name;
  localStorage.setItem(KEEP + "hero", name);
  for (const i of document.querySelectorAll(".pick input")) i.checked = i.value === name;
  const h = HEROES[name];
  const box = $("hero-text");
  box.style.setProperty("--hero", h.color);
  box.querySelector("h2").textContent = name;
  box.querySelector(".role").textContent = h.role;
  const [dt1, dd1, dt2, dd2] = box.querySelector("dl").children;
  [dt1.textContent, dd1.textContent] = h.skill;
  [dt2.textContent, dd2.textContent] = h.ult;
  order({ t: "menu", hero: name });
  lobby?.choose(name);
}

function menu() {
  show("menu");
  order({ t: "menu", hero });
}

// ---- a match ----

const NO_ONE = [false, false, false, false];

function begin(match) {
  finished = false;
  shown = {};
  $("feed").replaceChildren();
  $("offers").hidden = true;
  order({ t: "play", ...match });
  show("hud");
  stayAwake();
}

function solo() {
  const other = names.filter((n) => n !== hero).sort(() => Math.random() - 0.5);
  // Any two heroes can meet, so the other side is drawn from all four.
  const foes = [...names].sort(() => Math.random() - 0.5);
  const picks = [hero, other[0], foes[0], foes[1]].map((kind) => ({ kind, skill: level }));
  begin({ seed: crypto.getRandomValues(new Uint32Array(1))[0], picks, me: 0, leader: 0, people: NO_ONE.with(0, true) });
}

let shown = {};
let finished = false;
/** Changes the page only where a value is new. */
const put = (key, value, apply) => {
  if (shown[key] !== value) apply((shown[key] = value));
};

function face(box, h, i) {
  let f = box.children[i];
  if (!f) {
    f = document.createElement("div");
    f.className = "face";
    f.innerHTML = "<span></span><small></small>";
    box.append(f);
  }
  const key = `${box.id}${i}`;
  put(key + "k", h.kind, (k) => {
    f.style.setProperty("--hero", HEROES[k].color);
    f.setAttribute("role", "img");
  });
  put(key + "h", Math.round(h.hp * 40), (v) => f.style.setProperty("--hp", v / 40));
  put(key + "r", h.respawn, (v) => {
    f.classList.toggle("out", v > 0);
    f.firstChild.textContent = v || h.kind[0];
  });
  put(key + "l", h.level, (v) => {
    f.lastChild.textContent = v;
    f.setAttribute("aria-label", `${h.kind}, level ${v}`);
  });
}

function drawHud(h) {
  const me = h.heroes[h.me];
  const ours = h.heroes.filter((x) => x.ours);
  const theirs = h.heroes.filter((x) => !x.ours);
  ours.forEach((x, i) => face($("ours"), x, i));
  theirs.forEach((x, i) => face($("theirs"), x, i));

  const clock = h.overtime ? "Overtime" : `${Math.floor(h.left / 60)}:${String(h.left % 60).padStart(2, "0")}`;
  put("clock", clock, (v) => ($("clock").textContent = v));
  put("rush", h.rush, (v) => $("clock").classList.toggle("rush", v));
  put("beast", Math.round(h.beast * 200), (v) => ($("beast").style.left = `${50 + v / 4}%`));
  const [a, b] = h.push;
  const push = a > b ? "You are pushing" : b > a ? "They are pushing" : a ? "Even" : "Nobody at the tortoise";
  put("push", push, (v) => {
    $("push").textContent = v;
    $("push").style.color = a > b ? "var(--ours)" : b > a ? "var(--theirs)" : "";
  });

  put("count", h.won !== null ? "" : h.countdown ? String(h.countdown) : me.respawn ? `Back in ${me.respawn}` : "", (v) => {
    $("count").textContent = v;
    $("count").classList.toggle("words", v.length > 2);
    if (h.countdown) sound.play("count");
    else if (h.left > 238) sound.play("go");
  });

  const notice = h.lost
    ? "Lost the connection to the other players"
    : h.waiting
      ? "Waiting for the other players"
      : h.countdown || (h.left > 232 && !h.overtime)
        ? "Stand by the tortoise to push it to their crystal"
        : "";
  put("notice", notice, (v) => ($("notice").textContent = v));

  const color = HEROES[me.kind].color;
  put("mine", me.kind, () => $("hud").style.setProperty("--hero", color));
  put("skill", Math.round(h.skill * 50), (v) => {
    $("skill").style.setProperty("--full", v / 50);
    $("skill").classList.toggle("ready", v >= 50);
  });
  put("skill-s", h.skill_seconds > 0 ? String(Math.ceil(h.skill_seconds)) : "", (v) => ($("skill").lastChild.textContent = v));
  put("ult", Math.floor(h.ult * 100), (v) => {
    $("ult").style.setProperty("--full", v / 100);
    $("ult").classList.toggle("ready", v >= 100);
    $("ult").lastChild.textContent = v >= 100 ? "" : v + "%";
    if (v >= 100) sound.play("level", 0.6);
  });

  put("offer", h.pending && h.won === null ? h.offer.join() + h.pending : "", (v) => {
    const box = $("offers");
    box.hidden = !v;
    if (!v) return;
    box.replaceChildren(
      ...h.offer.map((u, i) => {
        const b = document.createElement("button");
        b.type = "button";
        b.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${icon(ICONS[u])}</svg><b></b><span></span>`;
        [b.children[1].textContent, b.children[2].textContent] = UPGRADES[u];
        b.style.animationDelay = `${i * 50}ms`;
        b.addEventListener("click", () => (thumb.push({ pick: i + 1 }), sound.play("button")));
        return b;
      }),
    );
  });

  for (const [down, by] of h.downs) {
    const d = h.heroes[down];
    const p = document.createElement("p");
    p.className = d.ours ? "bad" : "good";
    const who = down === h.me ? "You were" : `${d.ours ? "Your" : "Their"} ${d.kind} was`;
    const how = by === null ? "" : by === h.me ? " by you" : ` by ${h.heroes[by].ours ? "your" : "their"} ${h.heroes[by].kind}`;
    p.textContent = `${who} taken down${how}`;
    p.addEventListener("animationend", () => p.remove());
    $("feed").append(p);
    while ($("feed").children.length > 3) $("feed").firstChild.remove();
    if (down === h.me) navigator.vibrate?.(120);
  }

  if (h.won !== null && !finished) {
    finished = true;
    sound.play(h.won ? "won" : "lost");
    setTimeout(() => view === "hud" && ending(h), 2600);
  }
}

function ending(h) {
  show("end");
  awake?.release();
  const box = $("end");
  box.querySelector("h2").textContent = h.won ? "Your team won" : "Their team won";
  const goal = Math.abs(h.beast) >= 1;
  box.querySelector(".role").textContent = goal
    ? `The tortoise reached ${h.won ? "their" : "your"} crystal with ${Math.floor(h.left / 60)}:${String(h.left % 60).padStart(2, "0")} left.`
    : `Time ran out with the tortoise on ${h.won ? "their" : "your"} half.`;
  const rows = h.heroes.map((x, i) => [i, x]).sort(([, x], [, y]) => y.ours - x.ours);
  box.querySelector("tbody").replaceChildren(
    ...rows.map(([i, x]) => {
      const tr = document.createElement("tr");
      tr.style.color = `var(--${x.ours ? "ours" : "theirs"})`;
      const cells = [x.kind + (i === h.me ? " (you)" : ""), x.kills, x.deaths, x.damage, x.healing];
      tr.append(...cells.map((c) => Object.assign(document.createElement("td"), { textContent: c })));
      return tr;
    }),
  );
  $("again").textContent = lobby ? "Back to the room" : "Play again";
}

// ---- rooms ----

async function room(code, hosting) {
  $("join-dialog").close();
  lobby?.leave();
  lobby = null;
  $("code").textContent = code;
  show("room");
  order({ t: "menu", hero });
  history.replaceState(null, "", location.pathname + location.search + "#" + code);
  const link = location.href;
  drawTable();
  $("net-status").textContent = "Connecting";
  let last = "";
  const mine = (lobby = await Lobby.open(code, hosting, "", hero, {
    table: drawTable,
    start: (m) => (sound.play("button"), begin(m)),
    bytes: (slot, data) => (game.receive(slot, data), post()),
    left: (slot) => (order({ t: "left", slot }), post()),
    joined: (slot) => (order({ t: "joined", slot }), post()),
  }));
  drawTable();
  const { qrcode } = await import("./vendor/net.js");
  const qr = qrcode(0, "M");
  qr.addData(link);
  qr.make();
  $("qr").innerHTML = qr.createSvgTag({ scalable: true, margin: 0 });

  const since = Date.now();
  const watch = setInterval(() => {
    if (lobby !== mine) return clearInterval(watch);
    const others = lobby.peers.size;
    const waited = Date.now() - since > 15_000;
    let say = others ? `${others + 1} phones connected` : hosting ? "Waiting for friends to join" : "Looking for the room";
    if (!lobby.room.relays()) say = waited ? "Can't reach the servers that introduce phones to each other. Check the internet connection." : "Connecting";
    else if (!others && !hosting && waited) say = "Nobody found in this room. Check the letters, keep the room open on your friend's phone, and try Wi-Fi if one of you is on mobile data.";
    if (lobby.otherVersion) say = "The phones have different versions of the game. Reload the page on both.";
    if (say !== last) $("net-status").textContent = last = say;
  }, 500);
}

function drawTable() {
  const seats = lobby?.table.seats ?? [null, null, null, null];
  const me = lobby?.slot() ?? 0;
  const mySide = me >= 2 ? 1 : 0;
  $("seats").replaceChildren(
    ...[mySide, 1 - mySide].map((side) => {
      const box = document.createElement("div");
      box.className = "side";
      box.style.setProperty("--side", `var(--${side === mySide ? "ours" : "theirs"})`);
      box.innerHTML = `<h3>${side === mySide ? "Your team" : "Their team"}</h3>`;
      for (const i of [side * 2, side * 2 + 1]) {
        const s = seats[i];
        const b = document.createElement("button");
        b.type = "button";
        b.disabled = !!s || !lobby;
        b.textContent = s ? s.hero : "Bot";
        const small = document.createElement("small");
        small.textContent = s ? (i === me ? "You" : `Player ${i + 1}`) : "Tap to sit here";
        b.append(small);
        b.addEventListener("click", () => lobby?.sit(i));
        box.append(b);
      }
      return box;
    }),
  );
  const wait = lobby?.table.match && me < 0 ? "A match is running. Wait for the next one" : me < 0 && lobby?.table.host ? "The room is full" : "The other player starts the match";
  $("start").disabled = !lobby?.hosting;
  $("start").textContent = lobby?.hosting ? "Start" : wait;
}

function leaveRoom() {
  lobby?.leave();
  lobby = null;
  sessionStorage.removeItem(KEEP + "room");
  history.replaceState(null, "", location.pathname + location.search);
  menu();
}

function post() {
  for (const m of game.outbox()) lobby?.send(m[0], m.slice(1));
}

// ---- the page ----

let awake;
async function stayAwake() {
  awake = await navigator.wakeLock?.request("screen").catch(() => undefined);
}

const thumb = controls($("touch"), $("stick"), (m) => {
  if (view !== "hud") return;
  order({ t: "input", ...m });
  post();
});
document.addEventListener("keydown", (e) => view === "hud" && !document.querySelector("dialog[open]") && thumb.key(e, true));
document.addEventListener("keyup", (e) => view === "hud" && thumb.key(e, false));

$("skill").firstChild.innerHTML = icon("M13 2 5 14h6l-1 8 9-13h-6l0-7Z");
$("ult").firstChild.innerHTML = icon(ICONS[5]);
$("skill").addEventListener("pointerdown", () => thumb.push({ act: AUTO }));
$("ult").addEventListener("pointerdown", () => thumb.push({ act: ULT }));

const drawMute = () => {
  const waves = sound.isOn() ? "M16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11" : "M16 9l5 6M21 9l-5 6";
  for (const b of document.querySelectorAll(".mute")) {
    b.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${icon("M4 9v6h4l5 4V5L8 9H4Z" + waves)}</svg>`;
    b.setAttribute("aria-pressed", sound.isOn());
  }
};
for (const b of document.querySelectorAll(".mute")) b.addEventListener("click", () => (sound.setOn(!sound.isOn()), drawMute()));
drawMute();
document.addEventListener("pointerup", () => sound.wake());
document.addEventListener("keydown", () => sound.wake());

heroPicker($("heroes"), "hero");
heroPicker($("room-heroes"), "room-hero");
$("solo").addEventListener("click", solo);
$("friends").addEventListener("click", () => $("join-dialog").showModal());
$("how").addEventListener("click", () => $("how-dialog").showModal());
$("host").addEventListener("click", () => room(newCode(), true));
$("join").addEventListener("submit", (e) => {
  e.preventDefault();
  room(cleanCode($("join-code").value), false);
});
$("leave").addEventListener("click", leaveRoom);
$("start").addEventListener("click", () => lobby.start());
$("share").addEventListener("click", async () => {
  if (navigator.share) return navigator.share({ title: "Shove the Tortoise", url: location.href }).catch(() => {});
  await navigator.clipboard.writeText(location.href);
  $("share").textContent = "Link copied";
  setTimeout(() => ($("share").textContent = "Share link"), 2000);
});
$("quit").addEventListener("click", () => $("quit-dialog").showModal());
$("quit-dialog").addEventListener("close", (e) => {
  if (e.target.returnValue === "leave") lobby ? leaveRoom() : menu();
  e.target.returnValue = "";
});
$("done").addEventListener("click", () => (lobby ? leaveRoom() : menu()));
$("again").addEventListener("click", () => {
  if (!lobby) return solo();
  lobby.again();
  show("room");
  order({ t: "menu", hero });
  drawTable();
});

// Safari has no closedby yet: close a dialog with a tap beside it.
if (!("closedBy" in HTMLDialogElement.prototype)) {
  for (const d of document.querySelectorAll("dialog")) {
    d.addEventListener("click", (e) => {
      if (e.target !== d) return;
      const r = d.getBoundingClientRect();
      const inside = r.top <= e.clientY && e.clientY <= r.bottom && r.left <= e.clientX && e.clientX <= r.right;
      if (!inside) d.close();
    });
  }
}

document.addEventListener("visibilitychange", () => {
  if (!game) return;
  order({ t: document.hidden ? "hide" : "show" });
  post();
  thumb.stop();
  if (!document.hidden && view === "hud") stayAwake();
});
addEventListener("pagehide", () => lobby?.leave());
// A page brought back from the browser's memory has lost its connections.
addEventListener("pageshow", (e) => e.persisted && lobby && location.reload());

// ---- picture quality ----

const RATIOS = [1, 1.5, 2];
const asked = new URLSearchParams(location.search).get("quality");
let quality = Number(asked ?? localStorage.getItem(KEEP + "quality") ?? 2);
let slow = 0;
function setQuality(q) {
  quality = q;
  order({ t: "look", quality: q, ratio: Math.min(devicePixelRatio, RATIOS[q]) });
}
/** Steps down when frames take too long for a few seconds. */
function watchSpeed(ms) {
  if (asked !== null || quality === 0 || document.hidden) return;
  slow = ms > 21 ? slow + 1 : 0;
  if (slow < 40) return;
  slow = 0;
  setQuality(quality - 1);
  localStorage.setItem(KEEP + "quality", quality);
}

function tick() {
  requestAnimationFrame(tick);
  post();
  const h = JSON.parse(game.hud());
  for (const [name, volume] of h.sounds) sound.play(name, volume);
  if (view === "hud" && h.playing) drawHud(h);
  frames++;
  if (frames % 6 === 0) watchSpeed(h.ms);
  window.tortoise = h;
  if (frames === 12) {
    $("loading").classList.add("gone");
    setTimeout(() => ($("loading").hidden = true), 700);
  }
}
let frames = 0;

async function ready() {
  game = window.wasmBindings;
  setQuality(quality);
  chooseHero(hero);
  menu();
  tick();
  const code = cleanCode(location.hash);
  // A reload during a match goes back to it. The others know this phone by its token.
  if (code.length === 5) await room(code, false);
}
if (window.wasmBindings) ready();
else addEventListener("TrunkApplicationStarted", ready, { once: true });
