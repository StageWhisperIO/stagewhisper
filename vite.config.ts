import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import path from "path";
import { resolve } from "path";
import { thirdPartyNotices } from "./vite-third-party-notices";

const host = process.env.TAURI_DEV_HOST;

const OPTIMIZED_DEPS_PATH = "/.vite/deps/";

function revalidateOptimizedDepsInDev(): Plugin {
  return {
    name: "stagewhisper-revalidate-optimized-deps",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (req.url?.includes(OPTIMIZED_DEPS_PATH)) {
          const setHeader = res.setHeader.bind(res);
          res.setHeader = ((name: string, value: number | string | readonly string[]) =>
            setHeader(
              name,
              name.toLowerCase() === "cache-control" ? "no-cache" : value,
            )) as typeof res.setHeader;
        }
        next();
      });
    },
  };
}

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [revalidateOptimizedDepsInDev(), tailwindcss(), react(), ...thirdPartyNotices()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  build: {
    rollupOptions: {
      input: {
        main: resolve(__dirname, "index.html"),
        settings: resolve(__dirname, "settings.html"),
        session: resolve(__dirname, "session.html"),
        thirdPartyNotices: resolve(__dirname, "third-party-notices.html"),
      },
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
