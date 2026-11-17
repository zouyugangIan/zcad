import { defineConfig } from "vite";
import type { Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { createReadStream, existsSync, statSync } from "node:fs";
import path from "node:path";

const workspaceRoute = "/workspace/";
const workspaceRoot = path.resolve(__dirname, "public/workspace");

function contentTypeFor(filePath: string): string {
  const ext = path.extname(filePath).toLowerCase();
  switch (ext) {
    case ".html":
      return "text/html;charset=utf-8";
    case ".css":
      return "text/css;charset=utf-8";
    case ".js":
      return "text/javascript";
    case ".json":
      return "application/json";
    case ".wasm":
      return "application/wasm";
    case ".woff2":
      return "font/woff2";
    case ".jpeg":
    case ".jpg":
      return "image/jpeg";
    case ".png":
      return "image/png";
    default:
      return "application/octet-stream";
  }
}

function workspaceStaticPlugin(): Plugin {
  return {
    name: "hycad-command-workspace-static",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (!req.url) {
          next();
          return;
        }

        const requestUrl = new URL(req.url, "http://127.0.0.1");
        if (!requestUrl.pathname.startsWith(workspaceRoute)) {
          next();
          return;
        }

        const relativePath = decodeURIComponent(
          requestUrl.pathname.slice(workspaceRoute.length),
        );
        const normalizedRelativePath =
          relativePath.length === 0 || relativePath.endsWith("/")
            ? path.join(relativePath, "index.html")
            : relativePath;
        const resolvedPath = path.resolve(
          workspaceRoot,
          normalizedRelativePath,
        );
        if (
          resolvedPath !== workspaceRoot &&
          !resolvedPath.startsWith(`${workspaceRoot}${path.sep}`)
        ) {
          res.statusCode = 403;
          res.end("Forbidden");
          return;
        }

        if (!existsSync(resolvedPath)) {
          next();
          return;
        }

        const stat = statSync(resolvedPath);
        if (!stat.isFile()) {
          next();
          return;
        }

        res.setHeader("Content-Type", contentTypeFor(resolvedPath));
        res.setHeader("Cache-Control", "no-cache");
        res.setHeader("Content-Length", String(stat.size));
        createReadStream(resolvedPath).pipe(res);
      });
    },
  };
}

export default defineConfig({
  plugins: [workspaceStaticPlugin(), react()],
  base: "./",
  build: {
    outDir: "out",
    sourcemap: false,
    minify: "esbuild",
  },
  server: {
    port: 3000,
    host: "127.0.0.1",
  },
  preview: {
    port: 3000,
    host: "127.0.0.1",
  },
});
