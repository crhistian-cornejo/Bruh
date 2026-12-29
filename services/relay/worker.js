// The way round between a phone and its computer when they are on different networks. It passes sealed packets from one to the
// other and cannot read them: the keys are only at both ends (`link/src/relay.rs`). It keeps nothing and writes no log.
//
//   /r/<room>/host    the computer, which shows the secret the name of the room comes from
//   /r/<room>/phone   a phone, up to eight at once
//
// To the computer each packet goes after four bytes that say whose it is; alone, those four say that phone has gone.

const PHONES = 8;
const PACKET = 1500;
const ROOM = /^\/r\/([0-9a-f]{32})\/(host|phone)$/;

const no = (status, why) => new Response(why + "\n", { status, headers: { "cache-control": "no-store" } });

/** The room of a secret: the first half of its SHA-256. */
async function roomOf(secret) {
  const sum = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret)));
  return [...sum.slice(0, 16)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

export default {
  async fetch(request, env) {
    const [, room, end] = ROOM.exec(new URL(request.url).pathname) ?? [];
    if (!room) return no(404, "Nothing here.");
    // Only the rooms of its owner: without this, anybody who found the address would spend their quota.
    if (!(env.ROOMS ?? "").split(/[\s,]+/).includes(room)) return no(403, "Not one of my rooms.");
    if (request.headers.get("upgrade")?.toLowerCase() !== "websocket") return no(426, "WebSocket only.");
    // A page in a browser has no business here, and says where it comes from.
    if (request.headers.has("origin")) return no(403, "Not from a page.");
    if (end === "host") {
      const secret = /^Bearer ([0-9a-f]{64})$/.exec(request.headers.get("authorization") ?? "")?.[1];
      if (!secret || (await roomOf(secret)) !== room) return no(401, "Not your room.");
    }
    return env.ROOM.get(env.ROOM.idFromName(room)).fetch(request);
  },
};

/** One computer and its phones. It sleeps between packets with the lines open: all it knows is on the lines themselves. */
export class Room {
  constructor(ctx) {
    this.ctx = ctx;
  }

  async fetch(request) {
    const host = new URL(request.url).pathname.endsWith("/host");
    const phones = this.ctx.getWebSockets("phone");
    if (!host) {
      if (!this.host()) return no(503, "The computer is not here.");
      if (phones.length >= PHONES) return no(429, "Too many phones.");
    }
    const [theirs, mine] = Object.values(new WebSocketPair());
    if (host) {
      // The one before may be a line that died without saying so. Its phones begin again with the new one.
      for (const old of this.ctx.getWebSockets("host")) old.close(4000, "another");
      for (const phone of phones) phone.close(4001, "again");
      this.ctx.acceptWebSocket(mine, ["host"]);
    } else {
      const id = crypto.getRandomValues(new Uint32Array(1))[0];
      this.ctx.acceptWebSocket(mine, ["phone", `phone:${id}`]);
      mine.serializeAttachment(id);
    }
    return new Response(null, { status: 101, webSocket: theirs });
  }

  /** The last to come: one that was told to close is still listed for a moment. */
  host() {
    return this.ctx.getWebSockets("host").findLast((line) => line.readyState === WebSocket.OPEN);
  }

  webSocketMessage(line, packet) {
    // Text, or something longer than a packet, is not from Bruh.
    if (typeof packet === "string" || packet.byteLength > PACKET + 4) return line.close(1008, "not a packet");
    const id = line.deserializeAttachment();
    if (id === null) {
      if (packet.byteLength <= 4) return;
      const to = this.ctx.getWebSockets(`phone:${new DataView(packet).getUint32(0)}`)[0];
      send(to, packet.slice(4));
    } else if (packet.byteLength > 0) {
      send(this.host(), marked(id, packet));
    }
  }

  webSocketClose(line, code) {
    this.gone(line);
    // Codes that only say how it ended cannot be sent back.
    try { line.close(code >= 3000 || code === 1000 ? code : 1000); } catch {}
  }
  webSocketError(line) {
    this.gone(line);
  }
  gone(line) {
    const id = line.deserializeAttachment();
    if (id !== null) return send(this.host(), marked(id, new ArrayBuffer(0)));
    // Without the computer there is nobody to talk to, unless another line of it has come already.
    const now = this.host();
    if (!now || now === line) for (const phone of this.ctx.getWebSockets("phone")) phone.close(4002, "the computer left");
  }
}

function marked(id, packet) {
  const all = new Uint8Array(packet.byteLength + 4);
  new DataView(all.buffer).setUint32(0, id);
  all.set(new Uint8Array(packet), 4);
  return all.buffer;
}
/** A line may close between looking for it and writing on it. The packet is lost, which QUIC knows how to mend. */
function send(line, packet) {
  try { line?.send(packet); } catch {}
}
