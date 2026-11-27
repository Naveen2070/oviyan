// A plain static file server for no-build.spec.ts: it serves this package's files unchanged, with
// no bundling and no import rewriting. Node standard library only, localhost only.
import { createReadStream, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

createServer((request, response) => {
  const { pathname } = new URL(request.url ?? "/", "http://localhost");
  const file = resolve(root, `.${decodeURIComponent(pathname)}`);
  const type = types[extname(file)];
  const inside = file.startsWith(root + sep);
  if (!inside || !type || !statSync(file, { throwIfNoEntry: false })?.isFile()) {
    response.writeHead(404).end("not found");
    return;
  }
  response.writeHead(200, { "content-type": type });
  createReadStream(file).pipe(response);
}).listen(5190, "127.0.0.1");
