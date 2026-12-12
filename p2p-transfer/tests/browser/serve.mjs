import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";

const dist = resolve("dist");
const index = resolve(dist, "index.html");
await readFile(index);

const contentTypes = {
    ".html": "text/html; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".woff2": "font/woff2",
    ".webmanifest": "application/manifest+json",
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".wasm": "application/wasm",
    ".json": "application/json",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".ico": "image/x-icon",
};

createServer(async (request, response) => {
    try {
        const { pathname } = new URL(request.url, "http://127.0.0.1");
        const requested = resolve(dist, "." + decodeURIComponent(pathname));
        const file = ["/", "/diags", "/diags/"].includes(pathname) ? index : requested;
        if (!file.startsWith(dist + sep)) {
            response.writeHead(404).end();
            return;
        }

        const body = await readFile(file);
        response.writeHead(200, {
            "Content-Type": contentTypes[extname(file)] ?? "application/octet-stream",
            "Cache-Control": "no-cache",
        }).end(body);
    } catch (error) {
        const missing = ["ENOENT", "EISDIR", "ENOTDIR"].includes(error.code);
        response.writeHead(missing ? 404 : 500).end();
    }
}).listen(4173, "127.0.0.1");
