import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const walletLibEntry = path.resolve(
  __dirname,
  "../../wallet/tangem-connector/src/lib/index.ts"
);
const walletLibDir = path.resolve(
  __dirname,
  "../../wallet/tangem-connector/src/lib"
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
    fs: {
      allow: [path.resolve(__dirname, "../..")],
    },
  },
  build: {
    target: "es2022",
    sourcemap: true,
  },
});
