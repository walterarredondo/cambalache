// El conector de billeteras (`@cambalache/wallet`) aún vive como PoC en
// `lab/wallet/tangem-connector/` (estado `activo`, pendiente prueba con tarjeta física).
// Para que TypeScript y Vite resuelvan sus dependencias (`viem`, WalletConnect) sin una
// segunda instalación, enlazamos su `node_modules` al de esta app.
import { existsSync, lstatSync, symlinkSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const appModules = path.resolve(here, "../node_modules");
const walletDir = path.resolve(here, "../../../lab/wallet/tangem-connector");
const walletModules = path.join(walletDir, "node_modules");

if (!existsSync(walletDir)) {
  console.warn("[cambalache] no se encontró lab/wallet/tangem-connector; se omite el enlace");
  process.exit(0);
}

let present = false;
try {
  lstatSync(walletModules);
  present = true;
} catch {
  present = false;
}

if (!present) {
  symlinkSync(path.relative(walletDir, appModules), walletModules, "dir");
  console.log("[cambalache] dependencias del conector de billeteras enlazadas");
}
