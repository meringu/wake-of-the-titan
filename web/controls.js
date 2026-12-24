// One thumb: drag to walk, let go to attack, flick or tap to use the skill. Also mouse and keyboard.
export const CAST = 1, AUTO = 2, ULT = 4;

const FLICK_MS = 230;
const FLICK_PX = 26;
const REACH = 52;

export function controls(area, stick, send) {
  let touch = null;
  let move = [0, 0];
  let sent = "";
  const keys = new Set();

  const push = (more = {}) => {
    const m = { mx: move[0], my: move[1], act: 0, ax: 0, ay: 0, pick: 0, ...more };
    const key = `${m.mx.toFixed(2)} ${m.my.toFixed(2)}`;
    if (key === sent && !m.act && !m.pick) return;
    sent = key;
    send(m);
  };

  area.addEventListener("pointerdown", (e) => {
    if (e.pointerType === "mouse") {
      // With a mouse the skill goes where the pointer is, seen from the middle of the screen.
      const r = area.getBoundingClientRect();
      const [x, y] = [e.clientX - r.x - r.width / 2, r.height * 0.5 - (e.clientY - r.y)];
      const l = Math.hypot(x, y) || 1;
      return push({ act: CAST, ax: x / l, ay: y / l });
    }
    if (touch) return;
    e.preventDefault();
    area.setPointerCapture(e.pointerId);
    touch = { id: e.pointerId, x: e.clientX, y: e.clientY, x0: e.clientX, y0: e.clientY, at: e.timeStamp, trail: [] };
    stick.style.translate = `${e.clientX}px ${e.clientY}px`;
  });

  area.addEventListener("pointermove", (e) => {
    if (e.pointerId !== touch?.id) return;
    touch.trail.push([e.timeStamp, e.clientX, e.clientY]);
    if (touch.trail.length > 12) touch.trail.shift();
    let [dx, dy] = [e.clientX - touch.x, e.clientY - touch.y];
    const l = Math.hypot(dx, dy);
    // The stick follows a thumb that goes further than it reaches.
    if (l > REACH) {
      touch.x += dx * (1 - REACH / l);
      touch.y += dy * (1 - REACH / l);
      [dx, dy] = [(dx * REACH) / l, (dy * REACH) / l];
    }
    // A flick is over before walking starts.
    if (e.timeStamp - touch.at < 90) return;
    stick.classList.add("on");
    stick.style.translate = `${touch.x}px ${touch.y}px`;
    stick.firstElementChild.style.translate = `${dx}px ${dy}px`;
    const k = Math.min(l / (REACH * 0.55), 1) / (l || 1);
    const s = l > REACH ? l / REACH : 1;
    move = l < 9 ? [0, 0] : [dx * k * s, -dy * k * s];
    push();
  });

  const end = (e) => {
    if (e.pointerId !== touch?.id) return;
    const t = touch;
    touch = null;
    stick.classList.remove("on");
    stick.firstElementChild.style.translate = "";
    move = [0, 0];
    if (e.type === "pointercancel") return push();
    const [dx, dy] = [e.clientX - t.x0, e.clientY - t.y0];
    const l = Math.hypot(dx, dy);
    if (e.timeStamp - t.at < FLICK_MS) {
      if (l > FLICK_PX) return push({ act: CAST, ax: dx / l, ay: -dy / l });
      if (l < 12) return push({ act: AUTO });
    }
    push();
  };
  area.addEventListener("pointerup", end);
  area.addEventListener("pointercancel", end);
  area.addEventListener("contextmenu", (e) => e.preventDefault());

  const DIRS = { KeyW: [0, 1], KeyA: [-1, 0], KeyS: [0, -1], KeyD: [1, 0], ArrowUp: [0, 1], ArrowLeft: [-1, 0], ArrowDown: [0, -1], ArrowRight: [1, 0] };
  const walk = () => {
    let [x, y] = [0, 0];
    for (const k of keys) [x, y] = [x + DIRS[k][0], y + DIRS[k][1]];
    const l = Math.hypot(x, y) || 1;
    move = [x / l, y / l];
    push();
  };
  return {
    push,
    key(e, down) {
      if (DIRS[e.code]) {
        e.preventDefault();
        down ? keys.add(e.code) : keys.delete(e.code);
        walk();
      } else if (down && !e.repeat) {
        if (e.code === "Space") e.preventDefault(), push({ act: AUTO });
        if (e.code === "KeyE" || e.code === "KeyQ") push({ act: ULT });
        if (/^Digit[123]$/.test(e.code)) push({ pick: +e.code[5] });
      }
    },
    stop() {
      keys.clear();
      touch = null;
      move = [0, 0];
      sent = "";
      stick.classList.remove("on");
    },
  };
}
