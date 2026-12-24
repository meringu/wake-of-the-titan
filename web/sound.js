// All sounds are made here from tones and noise, so there are no sound files.
let ctx, out, music, noise;
let on = localStorage.getItem("shove-the-tortoise/sound") !== "off";

export const isOn = () => on;
export function setOn(v) {
  on = v;
  localStorage.setItem("shove-the-tortoise/sound", v ? "on" : "off");
  if (out) out.gain.setTargetAtTime(v ? 0.8 : 0, ctx.currentTime, 0.05);
}

/** Browsers only allow sound after a tap, so call this from one. */
export function wake() {
  if (!ctx) {
    ctx = new AudioContext({ latencyHint: "interactive" });
    const squeeze = new DynamicsCompressorNode(ctx, { threshold: -16, ratio: 5, attack: 0.004, release: 0.18 });
    out = new GainNode(ctx, { gain: on ? 0.8 : 0 });
    out.connect(squeeze).connect(ctx.destination);
    noise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
    const d = noise.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    music = new GainNode(ctx, { gain: 0.16 });
    music.connect(out);
    hum();
  }
  if (ctx.state !== "running" && !document.hidden) ctx.resume();
}
document.addEventListener("visibilitychange", () => {
  if (ctx) document.hidden ? ctx.suspend() : ctx.resume();
});

function tone(type, from, to, length, volume, delay = 0, bus = out) {
  const t = ctx.currentTime + delay;
  const o = new OscillatorNode(ctx, { type, frequency: from });
  const g = new GainNode(ctx, { gain: 0 });
  o.frequency.exponentialRampToValueAtTime(Math.max(to, 1), t + length);
  g.gain.setValueAtTime(0, t);
  g.gain.linearRampToValueAtTime(volume, t + Math.min(0.008, length / 4));
  g.gain.exponentialRampToValueAtTime(0.0001, t + length);
  o.connect(g).connect(bus);
  o.start(t);
  o.stop(t + length + 0.02);
}

function hiss(type, from, to, length, volume, q = 1, delay = 0) {
  const t = ctx.currentTime + delay;
  const s = new AudioBufferSourceNode(ctx, { buffer: noise, loop: true });
  const f = new BiquadFilterNode(ctx, { type, frequency: from, Q: q });
  const g = new GainNode(ctx, { gain: 0 });
  f.frequency.exponentialRampToValueAtTime(to, t + length);
  g.gain.setValueAtTime(0, t);
  g.gain.linearRampToValueAtTime(volume, t + Math.min(0.012, length / 4));
  g.gain.exponentialRampToValueAtTime(0.0001, t + length);
  s.connect(f).connect(g).connect(out);
  s.start(t, Math.random());
  s.stop(t + length + 0.02);
}

const chord = (notes, v, step = 0.07, length = 0.5) =>
  notes.forEach((n, i) => tone("triangle", n, n, length, v, i * step));

const SOUNDS = {
  swing: (v) => hiss("bandpass", 900, 2600, 0.13, v * 0.5, 1.2),
  "shoot-ember": (v) => (hiss("bandpass", 1400, 500, 0.16, v * 0.45), tone("sine", 520, 240, 0.12, v * 0.3)),
  "shoot-fern": (v) => tone("sine", 700, 1250, 0.09, v * 0.4),
  hit: (v) => (hiss("lowpass", 2400, 300, 0.10, v * 0.6), tone("triangle", 210, 80, 0.10, v * 0.6)),
  tap: (v) => tone("triangle", 330, 160, 0.05, v * 0.4),
  puff: (v) => hiss("lowpass", 1600, 200, 0.2, v * 0.5),
  pop: (v) => (hiss("lowpass", 3000, 180, 0.32, v * 0.8), tone("sine", 160, 45, 0.3, v * 0.8)),
  boom: (v) => (hiss("lowpass", 2200, 70, 0.9, v), tone("sine", 110, 28, 0.8, v)),
  heal: (v) => chord([659, 988], v * 0.3, 0.05, 0.35),
  flower: (v) => chord([523, 659, 784, 1047], v * 0.35, 0.05, 0.5),
  stun: (v) => (tone("square", 880, 440, 0.12, v * 0.12), tone("sine", 1320, 1320, 0.3, v * 0.2)),
  "cast-ember": (v) => (hiss("bandpass", 500, 2200, 0.35, v * 0.7), tone("sawtooth", 140, 320, 0.25, v * 0.15)),
  "cast-cairn": (v) => (hiss("lowpass", 300, 900, 0.45, v * 0.8), tone("sine", 70, 120, 0.4, v * 0.7)),
  "cast-fern": (v) => chord([587, 740, 880], v * 0.28, 0.035, 0.3),
  "cast-gale": (v) => hiss("bandpass", 700, 4200, 0.28, v * 0.8, 2),
  "ult-ember": (v) => (hiss("bandpass", 3000, 300, 1.0, v * 0.6), tone("sawtooth", 500, 90, 0.95, v * 0.16)),
  "ult-cairn": (v) => (tone("sine", 60, 30, 0.9, v), hiss("lowpass", 900, 90, 0.8, v)),
  "ult-fern": (v) => chord([392, 494, 587, 784, 988], v * 0.32, 0.06, 0.9),
  "ult-gale": (v) => [0, 0.2, 0.4, 0.6].forEach((d) => hiss("bandpass", 600, 3200, 0.3, v * 0.6, 2.5, d)),
  down: (v) => (tone("triangle", 440, 70, 0.6, v * 0.6), hiss("lowpass", 1800, 120, 0.5, v * 0.6)),
  respawn: (v) => tone("sine", 300, 900, 0.4, v * 0.35),
  level: (v) => chord([523, 784, 1047], v * 0.4, 0.06, 0.4),
  rush: (v) => [0, 0.22].forEach((d) => (tone("sawtooth", 98, 98, 0.5, v * 0.25, d), tone("sine", 196, 196, 0.6, v * 0.4, d))),
  count: () => tone("triangle", 440, 440, 0.18, 0.4),
  go: () => chord([523, 784], 0.4, 0, 0.5),
  won: () => chord([392, 523, 659, 784, 1047], 0.4, 0.13, 1.0),
  lost: () => chord([392, 349, 311, 262], 0.35, 0.2, 0.9),
  button: () => tone("sine", 620, 880, 0.06, 0.2),
  join: () => chord([587, 880], 0.3, 0.09, 0.3),
};

const last = {};
export function play(name, volume = 1) {
  if (!ctx || !on || ctx.state !== "running") return;
  // The same sound many times at once is only louder.
  if (ctx.currentTime - (last[name] ?? -1) < 0.035) return;
  last[name] = ctx.currentTime;
  SOUNDS[name]?.(volume);
}

/** Slow chords and a few plucked notes, picked by chance from one scale. */
function hum() {
  const chords = [[110, 164.8, 220, 261.6], [87.3, 130.8, 174.6, 220], [98, 146.8, 196, 246.9], [82.4, 123.5, 164.8, 196]];
  const scale = [440, 523.3, 587.3, 659.3, 784, 880];
  let bar = 0;
  const next = () => {
    if (ctx.state === "running" && on) {
      const t = ctx.currentTime;
      for (const n of chords[bar++ % 4]) {
        const o = new OscillatorNode(ctx, { type: "triangle", frequency: n, detune: Math.random() * 8 - 4 });
        const g = new GainNode(ctx, { gain: 0 });
        g.gain.setValueAtTime(0, t);
        g.gain.linearRampToValueAtTime(0.16, t + 2);
        g.gain.linearRampToValueAtTime(0, t + 6.4);
        o.connect(g).connect(music);
        o.start(t);
        o.stop(t + 6.5);
      }
      for (let i = 0; i < 6; i++) {
        if (Math.random() < 0.55) {
          const n = scale[Math.floor(Math.random() * scale.length)];
          tone("sine", n, n, 1.4, 0.22, i * 0.8 + 0.2, music);
        }
      }
    }
    setTimeout(next, 4800);
  };
  next();
}
