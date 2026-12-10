import path from "node:path";
import { defineConfig } from "vitest/config";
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
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/__tests__/setup.ts"],
    include: ["src/__tests__/**/*.test.{ts,tsx}"],
    testTimeout: 15_000,
    clearMocks: true,
    restoreMocks: true,
  },
});
