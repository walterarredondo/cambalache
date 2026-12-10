# Recuperación autónoma sin servidor (`/recuperar`)

**ID:** `LAW-UI-RECOVERY`  
Volver a [law/ui/index.md](./index.md).

---

## UI-REC-001 — Descarga de respaldo local sin secretos ajenos
- **ID:** `UI-REC-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Al bloquear fondos en `CambalacheHTLC.sol`, la UI ofrece descargar `respaldo-trato-<id>.json` con `chainId`, `rpcUrl`, `htlcContractAddress`, `lockId`, `hashlock`, `timelock`, `sender`, `recipient`, `token` y `amount`, sin incluir claves privadas ni `preimages` de la contraparte.

**Razón:** Permite a cada usuario recuperar sus fondos de manera autónoma aun si desaparecen el servidor y su historial local (`CAMB-PRIN-001`, `CAMB-PRIN-003`).

---

## UI-REC-002 — Operación 100% desconectada del backend Cambalache
- **ID:** `UI-REC-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La ruta `/recuperar` opera exclusivamente contra el RPC EVM y `packages/cambalache-wallet` (soportando Tangem Wallet y wallets de navegador) sin realizar ninguna petición a `cambalache-server`, permitiendo consultar el bloqueo y ejecutar `refund` al vencer el plazo o `claim` si se dispone de la autorización liberada.

**Razón:** Demuestra de forma verificable «si nuestros servidores desaparecen, tu dinero sigue a salvo» (`CAMB-PRIN-001`, `CAMB-PRIN-003`).
