// The pairing relay between a game and the phones that bowl in it. Each QR
// code names one room; the game joins as `game`, and each phone as `phone`
// with an id of its own. Nothing is kept.
//
//   GET …/pair/<room>?role=game            (a WebSocket upgrade)
//   GET …/pair/<room>?role=phone&id=<id>
//
// What a phone says reaches the game as `<id>:<message>`. What the game says
// is `<id>:<message>`, for one phone, or `*:<message>`, for all, and reaches
// them as `<message>`. Which phones may play is for the game to say.
//
// It answers under any path ending so, so it can sit beside the game at
// andrewyao.app/bowling/pair/ as well as on its own workers.dev name.

// Room names are 32 hex digits: 16 random bytes the game made up. A phone's
// are 16.
const PAIR = /\/pair\/([0-9a-f]{32})$/;
const ID = /^[0-9a-f]{16}$/;
// The most one message may carry, in characters.
const LARGEST = 4096;
// The most phones in a room: more than can play, so that one too many can be
// told so.
const PHONES = 6;
// A room with nothing said for this long is closed, in milliseconds.
const IDLE = 30 * 60 * 1000;
// How often talk puts that off, in milliseconds: each time is billed as a
// row written, and a phone says thirty things a second.
const PUT_OFF_EVERY = 60 * 1000;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const room = PAIR.exec(url.pathname)?.[1];
    if (!room) {
      return new Response("Not found", { status: 404 });
    }
    if (!tagOf(url)) {
      return new Response("Say role=game, or role=phone and an id", { status: 400 });
    }
    if (request.headers.get("Upgrade") !== "websocket") {
      return new Response("Expected a WebSocket", { status: 426 });
    }
    const stub = env.ROOMS.get(env.ROOMS.idFromName(room));
    return stub.fetch(request);
  },
};

// `game`, or the phone's id.
function tagOf(url) {
  const id = url.searchParams.get("id") ?? "";
  switch (url.searchParams.get("role")) {
    case "game":
      return "game";
    case "phone":
      return ID.test(id) ? id : null;
    default:
      return null;
  }
}

export class Room {
  constructor(state) {
    this.state = state;
    // When closing was last put off. Forgotten if the room is unloaded,
    // which only means putting it off again.
    this.putOffAt = -Infinity;
  }

  async fetch(request) {
    const tag = tagOf(new URL(request.url));
    const [client, server] = Object.values(new WebSocketPair());
    const others = this.phones().filter((id) => id !== tag);
    if (tag !== "game" && others.length >= PHONES) {
      server.accept();
      server.close(4002, "full");
      return new Response(null, { status: 101, webSocket: client });
    }
    // The same end come back takes over from its old socket.
    for (const old of this.state.getWebSockets(tag)) {
      old.close(4000, "replaced");
    }
    this.state.acceptWebSocket(server, [tag]);
    const joined = JSON.stringify({ peer: "joined" });
    if (tag === "game") {
      for (const id of this.phones()) {
        this.send(id, joined);
        this.send("game", `${id}:${joined}`);
      }
    } else {
      this.send("game", `${tag}:${joined}`);
      if (this.open("game").length > 0) {
        this.send(tag, joined);
      }
    }
    await this.putOff();
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws, message) {
    if (typeof message !== "string" || message.length > LARGEST) {
      return;
    }
    const [tag] = this.state.getTags(ws);
    if (tag === "game") {
      const colon = message.indexOf(":");
      const to = message.slice(0, colon);
      const text = message.slice(colon + 1);
      for (const id of to === "*" ? this.phones() : [to].filter((id) => ID.test(id))) {
        this.send(id, text);
      }
    } else {
      this.send("game", `${tag}:${message}`);
    }
    await this.putOff();
  }

  async webSocketClose(ws, code) {
    this.left(ws);
    // Answered, or the other end waits. 1005 and 1006 can't be sent.
    ws.close(code === 1005 || code === 1006 ? 1000 : code);
  }

  async webSocketError(ws) {
    this.left(ws);
  }

  left(ws) {
    const [tag] = this.state.getTags(ws);
    // A socket replaced by a newer one has not left.
    if (this.open(tag).some((s) => s !== ws)) {
      return;
    }
    const left = JSON.stringify({ peer: "left" });
    if (tag === "game") {
      this.phones().forEach((id) => this.send(id, left));
    } else {
      this.send("game", `${tag}:${left}`);
    }
  }

  async putOff() {
    const now = Date.now();
    if (now - this.putOffAt < PUT_OFF_EVERY) {
      return;
    }
    this.putOffAt = now;
    await this.state.storage.setAlarm(now + IDLE);
  }

  async alarm() {
    for (const ws of this.state.getWebSockets()) {
      ws.close(4001, "idle");
    }
  }

  // The sockets that can be sent to: one replaced stays listed until its
  // phone answers the close, and a phone off its network never does.
  open(tag) {
    return this.state
      .getWebSockets(tag)
      .filter((ws) => ws.readyState === WebSocket.OPEN);
  }

  // The ids of the phones here.
  phones() {
    const tags = this.open().map((ws) => this.state.getTags(ws)[0]);
    return [...new Set(tags)].filter((tag) => tag !== "game");
  }

  send(tag, text) {
    for (const ws of this.open(tag)) {
      ws.send(text);
    }
  }
}
