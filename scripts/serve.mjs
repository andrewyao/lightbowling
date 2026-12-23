// Serves the built page, and passes the phones' sockets at pair/ on to the
// relay `just relay-dev` runs, as the deployed page's own path does. So one
// https tunnel to it is enough to try it with real phones, whose sensors
// want https. (Trunk's own proxy drops a socket at the first message down.)
//
//   node scripts/serve.mjs [PORT]
import { createReadStream } from "node:fs";
import { stat } from "node:fs/promises";
import { createServer } from "node:http";
import { connect } from "node:net";
import { extname, join, normalize } from "node:path";

const dist = new URL("../crates/client/dist/", import.meta.url).pathname;
const port = Number(process.argv[2] ?? 8080);
const relay = { host: "127.0.0.1", port: Number(process.env.RELAY_PORT ?? 8787) };
const KINDS = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".wasm": "application/wasm",
};

const server = createServer(async (request, response) => {
  const path = normalize(decodeURI(new URL(request.url, "http://page").pathname));
  const file = join(dist, path.endsWith("/") ? `${path}index.html` : path);
  const found = await stat(file).catch(() => null);
  if (!found?.isFile()) {
    response.writeHead(404).end("Not found");
    return;
  }
  response.writeHead(200, {
    "Content-Type": KINDS[extname(file)] ?? "application/octet-stream",
    "Content-Length": found.size,
    "Cache-Control": "no-store",
  });
  createReadStream(file).pipe(response);
});

server.on("upgrade", (request, socket, head) => {
  if (!request.url.startsWith("/pair/")) {
    socket.destroy();
    return;
  }
  const on = connect(relay, () => {
    const lines = [`GET ${request.url} HTTP/1.1`];
    for (let i = 0; i < request.rawHeaders.length; i += 2) {
      lines.push(`${request.rawHeaders[i]}: ${request.rawHeaders[i + 1]}`);
    }
    on.write(`${lines.join("\r\n")}\r\n\r\n`);
    on.write(head);
    on.pipe(socket).pipe(on);
  });
  on.on("error", () => socket.destroy());
  socket.on("error", () => on.destroy());
});

server.on("clientError", (_, socket) => socket.destroy());
server.listen(port, "127.0.0.1", () => console.log(`http://127.0.0.1:${port}`));
