import QRCode from "qrcode";
import React, { useEffect, useState } from "react";

export interface QrCodeSvgProps {
  value: string;
  size?: number;
  label?: string;
}

export function QrCodeSvg({
  value,
  size = 220,
  label = "Código QR para escanear con la app de Tangem",
}: QrCodeSvgProps): React.ReactElement {
  const [svgMarkup, setSvgMarkup] = useState<string>("");

  useEffect(() => {
    let active = true;
    QRCode.toString(value, {
      type: "svg",
      width: size,
      margin: 2,
      color: {
        dark: "#14212d",
        light: "#ffffff",
      },
    })
      .then((svg) => {
        if (active) {
          setSvgMarkup(svg);
        }
      })
      .catch(() => {
        if (active) {
          setSvgMarkup("");
        }
      });

    return () => {
      active = false;
    };
  }, [value, size]);

  return (
    <div
      className="qr-frame"
      role="img"
      aria-label={label}
      style={{ width: size, height: size }}
    >
      {svgMarkup ? (
        <div
          className="qr-svg-inner"
          dangerouslySetInnerHTML={{ __html: svgMarkup }}
        />
      ) : (
        <div className="qr-loading">Generando código...</div>
      )}
    </div>
  );
}
