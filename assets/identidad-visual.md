# Identidad visual de Cambalache

## Logo

| Archivo | Uso |
|---|---|
| `assets/logo.webp` | Original (2048 × 2048, fondo transparente). Fuente para cualquier derivado. |
| `assets/logo-480.png` | Logo completo para documentos y README. |
| `assets/logo-mark.png` | Símbolo «C» (512 px) para avatares y redes. |
| `apps/web/public/brand/` | Derivados web: `mark.png`, `logo.webp`, favicons 32/64, `apple-touch-icon.png`, íconos 192/512. |

- En la barra superior: símbolo + palabra **CAMBALACHE** en mayúsculas, peso 800, espaciado amplio.
- Deja alrededor del logo un margen libre de al menos la mitad del alto del símbolo.
- No deformes, rotes, recolorees ni agregues sombras al logo. Sobre fondos oscuros, usa el
  símbolo sobre un círculo blanco o la versión completa sobre azul noche.

## Colores

| Nombre | Hex | Uso |
|---|---|---|
| Azul noche | `#0A1229` | Texto principal, botones primarios, fondos oscuros, `theme-color`. |
| Cian Cambalache | `#01DEF5` | Acentos sobre fondos oscuros: nodos activos, brillos, foco. |
| Verde azulado | `#0B7F93` | Acentos y enlaces **sobre blanco** (el cian no alcanza contraste AA sobre blanco). |
| Fondo | `#F4F7FB` | Fondo general de la app. |
| Superficie | `#FFFFFF` | Tarjetas. |
| Verde | `#0F7A52` | Éxito, «Aprobar entrega». |
| Ámbar | `#9A5B00` | Avisos, «Red de prueba», borrado en curso. |
| Rojo | `#B3261E` | Errores, «Rechazar trato». |

Los colores viven como variables CSS en `apps/web/src/styles/app.css` (`--ink`, `--cyan`, `--teal`…).

## Tipografía

- Inter si está instalada; si no, la fuente del sistema (Segoe UI, `system-ui`, Roboto…). No se descargan fuentes externas.
- Títulos: peso 700–800, interlineado ajustado. Texto: 16 px, interlineado 1.55.
- Monoespaciada solo para direcciones abreviadas y el acordeón técnico.

## Tono

- Español cotidiano, frases cortas, segunda persona: «Te toca», «Deposita 0.5 ETH».
- Una acción principal por pantalla. Nada de jerga técnica en las vistas principales
  (`UI-LANG-001`); los detalles técnicos van al acordeón cerrado (`UI-LANG-002`).
- Prometer solo lo que funciona hoy (`CAMB-PRIN-008`).
