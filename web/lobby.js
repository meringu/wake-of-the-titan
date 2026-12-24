// Finds the other phones and keeps a table of who plays which hero.
//
// Public Nostr relays introduce the phones to each other. After that they talk directly over WebRTC.
// The phone that opened the room decides the table; if it leaves, the next one in the table does.

const ROOM_LETTERS = "ABCDEFGHJKMNPQRSTUVWXYZ";
export const newCode = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(5)), (n) => ROOM_LETTERS[n % ROOM_LETTERS.length]).join("");
export const cleanCode = (s) => s.toUpperCase().replace(/[^A-Z]/g, "").slice(0, 5);

/** The same person after reloading the page, but not in a second tab. */
function token() {
  let t = sessionStorage.getItem("shove-the-tortoise/me");
  if (!t) sessionStorage.setItem("shove-the-tortoise/me", (t = crypto.randomUUID()));
  return t;
}

/** For tests: tabs of one browser, without the internet. */
function localRoom(code) {
  const me = crypto.randomUUID();
  const channel = new BroadcastChannel("shove-the-tortoise/" + code);
  const known = new Set();
  let onJoin, onLeave;
  const handlers = {};
  let open = true;
  const meet = (id) => {
    if (known.has(id)) return;
    known.add(id);
    channel.postMessage({ from: me, to: id, hi: true });
    onJoin?.(id);
  };
  channel.onmessage = ({ data: m }) => {
    if (m.to && m.to !== me) return;
    if (m.hi) return meet(m.from);
    if (m.bye) return known.delete(m.from) && onLeave?.(m.from);
    handlers[m.name]?.(m.data, m.from);
  };
  setTimeout(() => channel.postMessage({ from: me, hi: true }));
  return {
    onJoin: (f) => (onJoin = f),
    onLeave: (f) => (onLeave = f),
    channel: (name, f) => {
      handlers[name] = f;
      return (data, to) => open && channel.postMessage({ from: me, to, name, data });
    },
    relays: () => 1,
    leave: () => ((open = false), channel.postMessage({ from: me, bye: true }), channel.close()),
  };
}

async function realRoom(code) {
  const { joinRoom, getRelaySockets } = await import("./vendor/net.js");
  const room = joinRoom(
    { appId: "shove-the-tortoise.henare.dev/1", password: "shove-the-tortoise-" + code, identity: "none", relayConfig: { redundancy: 7 } },
    code,
  );
  return {
    onJoin: (f) => room.onPeerJoin(({ peerId }) => f(peerId)),
    onLeave: (f) => room.onPeerLeave(({ peerId }) => f(peerId)),
    channel: (name, f) => {
      const action = room.makeAction(name);
      action.onMessage((data, { peerId }) => f(data, peerId));
      return (data, to) => action.send(data, to ? { target: to } : undefined).catch(() => {});
    },
    relays: () => Object.values(getRelaySockets()).filter((s) => s.readyState === 1).length,
    leave: () => room.leave(),
  };
}

/** The name of the game file changes with every version. Phones with different rules can't play together. */
const VERSION = document.querySelector('link[href*="_bg.wasm"]')?.href.match(/([0-9a-f]{8,})_bg/)?.[1] ?? "";

const KINDS = ["Ember", "Cairn", "Fern", "Gale"];

/**
 * `events` has `table()` when the table changed, `start(match)`, `bytes(slot, data)`, `left(slot)`, `joined(slot)` and
 * `closed(why)`.
 */
export class Lobby {
  static async open(code, hosting, name, hero, events) {
    const local = new URLSearchParams(location.search).get("net") === "local";
    const lobby = new Lobby();
    lobby.code = code;
    lobby.events = events;
    lobby.token = token();
    lobby.hosting = hosting;
    lobby.me = { token: lobby.token, name, hero, version: VERSION };
    /** Peer id to token. */
    lobby.peers = new Map();
    lobby.level = 1;
    lobby.table = { seats: [null, null, null, null], host: hosting ? lobby.token : null, match: null };
    if (hosting) lobby.table.seats[0] = { ...lobby.me };
    lobby.room = local ? localRoom(code) : await realRoom(code);
    lobby.sendBytes = lobby.room.channel("bytes", (d, from) => {
      const slot = lobby.slotOf(from);
      if (slot >= 0) events.bytes(slot, d instanceof Uint8Array ? d : new Uint8Array(d));
    });
    lobby.sendTalk = lobby.room.channel("talk", (m, from) => lobby.hear(m, from));
    lobby.room.onJoin((id) => {
      lobby.sendTalk({ hello: lobby.me }, id);
      if (lobby.hosting) lobby.sendTalk({ table: lobby.table }, id);
    });
    lobby.room.onLeave((id) => lobby.gone(id));
    // Whoever opened the room and then reloaded the page finds nobody: open it again.
    if (!hosting && sessionStorage.getItem("shove-the-tortoise/room") === code) {
      setTimeout(() => {
        if (lobby.peers.size || lobby.table.host || lobby.closed) return;
        lobby.hosting = true;
        lobby.table.host = lobby.token;
        lobby.seat(lobby.me);
      }, 7000);
    }
    sessionStorage.setItem("shove-the-tortoise/room", code);
    return lobby;
  }

  slot() {
    return this.table.seats.findIndex((s) => s?.token === this.token);
  }
  slotOf(id) {
    const t = this.peers.get(id);
    return t ? this.table.seats.findIndex((s) => s?.token === t) : -1;
  }
  peerAt(slot) {
    const t = this.table.seats[slot]?.token;
    return t && [...this.peers].find(([, token]) => token === t)?.[0];
  }
  connected(slot) {
    return slot === this.slot() || !!this.peerAt(slot);
  }
  send(slot, bytes) {
    const id = this.peerAt(slot);
    if (id) this.sendBytes(bytes, id);
  }

  hear(m, from) {
    if (m.hello && m.hello.version !== VERSION) {
      this.otherVersion = true;
      return this.events.table();
    }
    if (m.hello) {
      const again = this.peers.get(from) === m.hello.token;
      this.peers.set(from, m.hello.token);
      if (this.hosting) this.seat(m.hello);
      const slot = this.slotOf(from);
      if (this.table.match && slot >= 0 && !again) this.events.joined(slot);
    }
    // A table only counts from someone who has said hello.
    if (!this.peers.has(from)) return;
    if (m.table && !this.hosting) {
      const before = this.table.match;
      this.table = m.table;
      if (this.table.match && this.table.match.seed !== before?.seed && this.slot() >= 0) this.begin(m.now !== true);
    }
    // Two phones that both think they decide: the one earlier in the table does.
    if (m.table && this.hosting && m.table.host !== this.token && m.table.host < this.token) {
      this.hosting = false;
      this.table = m.table;
      this.sendTalk({ hello: this.me });
    }
    if (m.move && this.hosting) this.move(this.peers.get(from), m.move);
    this.events.table();
  }

  /** Finds a seat for someone new, or updates what they said about themselves. */
  seat(person) {
    const { seats, match } = this.table;
    let n = seats.findIndex((s) => s?.token === person.token);
    if (n < 0 && !match) n = [2, 1, 3, 0].find((i) => !seats[i]) ?? -1;
    if (n >= 0) seats[n] = { ...seats[n], token: person.token, name: person.name, hero: match ? seats[n].hero : person.hero };
    this.tell();
  }

  move(token, to) {
    const { seats, match } = this.table;
    const from = seats.findIndex((s) => s?.token === token);
    if (match || from < 0 || seats[to]) return;
    seats[to] = seats[from];
    seats[from] = null;
    this.tell();
  }

  /** Asks for another seat. */
  sit(to) {
    if (this.hosting) this.move(this.token, to);
    else this.sendTalk({ move: to });
  }

  choose(hero) {
    this.me.hero = hero;
    if (this.hosting) this.seat(this.me);
    else this.sendTalk({ hello: this.me });
  }

  tell(now) {
    this.sendTalk({ table: this.table, now });
    this.events.table();
  }

  gone(id) {
    const slot = this.slotOf(id);
    const token = this.peers.get(id);
    this.peers.delete(id);
    if (!token || [...this.peers.values()].includes(token)) return;
    if (this.table.match) {
      if (slot >= 0) this.events.left(slot);
    } else if (slot >= 0 && this.hosting) {
      this.table.seats[slot] = null;
    }
    if (token === this.table.host) {
      const first = this.table.seats.findIndex((s, i) => s && s.token !== token && this.connected(i));
      if (first === this.slot()) {
        this.hosting = true;
        this.table.host = this.token;
        if (!this.table.match && slot >= 0) this.table.seats[slot] = null;
      }
    }
    if (this.hosting) this.tell();
    this.events.table();
  }

  /** The host starts the match for everyone. Empty seats get bots. */
  start() {
    const taken = this.table.seats.map((s) => s?.hero).filter(Boolean);
    const free = KINDS.filter((k) => !taken.includes(k)).sort(() => Math.random() - 0.5);
    this.table.match = {
      seed: crypto.getRandomValues(new Uint32Array(1))[0],
      people: this.table.seats.map((s, i) => !!s && this.connected(i)),
      picks: this.table.seats.map((s) => ({ kind: s?.hero ?? free.pop() ?? "Cairn", skill: this.level })),
      leader: this.slot(),
    };
    this.tell(true);
    this.begin(false);
  }

  begin(back) {
    this.events.start({ ...this.table.match, me: this.slot(), back, people: back ? [0, 1, 2, 3].map((i) => this.connected(i)) : this.table.match.people });
  }

  /** After a match: back to the table, with everyone still here. */
  again() {
    if (!this.hosting) return;
    this.table.match = null;
    this.table.seats = this.table.seats.map((s, i) => (s && this.connected(i) ? s : null));
    this.tell();
  }

  leave() {
    this.closed = true;
    this.room.leave();
  }
}
