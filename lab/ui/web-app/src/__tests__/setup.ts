import "@testing-library/jest-dom/vitest";
import { webcrypto } from "node:crypto";

// Garantiza Web Crypto (getRandomValues y SubtleCrypto) consistente en jsdom
if (!globalThis.crypto?.subtle) {
  Object.defineProperty(globalThis, "crypto", {
    value: webcrypto,
    configurable: true,
  });
}
