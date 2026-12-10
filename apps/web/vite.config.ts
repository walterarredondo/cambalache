import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const walletLibEntry = path.resolve(
  __dirname,
  "../../lab/wallet/tangem-connector/src/lib/index.ts"
);
const walletLibDir = path.resolve(
  __dirname,
  "../../lab/wallet/tangem-connector/src/lib"
);

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: [
      { find: /^@cambalache\/wallet$/, replacement: walletLibEntry },
      { find: /^@cambalache\/wallet\/(.*)$/, replacement: `${walletLibDir}/$1` },
    ],
    dedupe: ["react", "react-dom", "viem", "@walletconnect/ethereum-provider"],
  },
  server: {
    port: 5176,
    strictPort: false,
    proxy: {
      "/api": {
        target: process.env.CAMBALACHE_SERVER_URL ?? "http://127.0.0.1:8080",
        changeOrigin: false,
      },
    },
    fs: {
      allow: [path.resolve(__dirname, "../..")],
    },
  },
  build: {
    target: "es2022",
    sourcemap: true,
  },
});
