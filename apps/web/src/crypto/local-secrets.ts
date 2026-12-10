import { chacha20poly1305 } from "@noble/ciphers/chacha";
import { x25519 } from "@noble/curves/ed25519";
import { hkdf } from "@noble/hashes/hkdf";
import { sha256 } from "@noble/hashes/sha2";

export const PREIMAGE_BYTE_LENGTH = 32;
export const X25519_KEY_BYTE_LENGTH = 32;
export const CHACHA20_NONCE_BYTE_LENGTH = 12;
export const E2EE_INFO_PREFIX = "cambalache-ahb-share-v1|";

export interface XssShare {
  readonly partyId: number;
  readonly totalParties: number;
  readonly bytes: Uint8Array;
}

export interface ShareEnvelope {
  /** Clave pública efímera X25519 del cliente en hex minúscula (64 caracteres, 32 bytes). */
  e2eeEphemeralPubkey: string;
  /** Nonce ChaCha20-Poly1305 en hex minúscula (24 caracteres, 12 bytes). */
  nonce: string;
  /** Ciphertext + Poly1305 tag (48 bytes = 96 caracteres hex) en hex minúscula. */
  ciphertext: string;
  /** Representación base64 equivalente de la clave pública efímera X25519. */
  e2eeEphemeralPubkeyBase64: string;
  /** Representación base64 equivalente del nonce de 12 bytes. */
  nonceBase64: string;
  /** Representación base64 equivalente del ciphertext + tag Poly1305. */
  ciphertextBase64: string;
}

export interface EncryptedDealSharePacket {
  partyId: number;
  envelope: ShareEnvelope;
}

export interface PreparedLocalSecretBundle {
  /** Compromiso público SHA-256 (0x + 64 hex). */
  hashlockHex: `0x${string}`;
  /** Sobres cifrados E2EE (uno por cada nodo AHB 0..n-1). Jamás contiene el secreto en claro. */
  envelopes: EncryptedDealSharePacket[];
}

export function wipeBytes(buffer: Uint8Array | undefined | null): void {
  if (!buffer) {
    return;
  }
  buffer.fill(0);
}

export function bytesToHexPlain(bytes: Uint8Array): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 1) {
    out += (bytes[i] ?? 0).toString(16).padStart(2, "0");
  }
  return out;
}

export function bytesToPrefixedHex(bytes: Uint8Array): `0x${string}` {
  return `0x${bytesToHexPlain(bytes)}`;
}

export function hexToBytesFlexible(input: string, expectedLength?: number): Uint8Array {
  const cleaned = input.startsWith("0x") || input.startsWith("0X") ? input.slice(2) : input;
  if (cleaned.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(cleaned)) {
    throw new Error("Cadena hexadecimal inválida.");
  }
  const byteLength = cleaned.length / 2;
  if (expectedLength !== undefined && byteLength !== expectedLength) {
    throw new Error(
      `Longitud inválida: se esperaban ${expectedLength} bytes y se recibieron ${byteLength}.`
    );
  }
  const out = new Uint8Array(byteLength);
  for (let i = 0; i < byteLength; i += 1) {
    out[i] = Number.parseInt(cleaned.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

export function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i] ?? 0);
  }
  if (typeof globalThis.btoa === "function") {
    return globalThis.btoa(binary);
  }
  return Buffer.from(bytes).toString("base64");
}

export function base64ToBytes(encoded: string, expectedLength?: number): Uint8Array {
  let out: Uint8Array;
  if (typeof globalThis.atob === "function") {
    const binary = globalThis.atob(encoded);
    out = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      out[i] = binary.charCodeAt(i);
    }
  } else {
    out = new Uint8Array(Buffer.from(encoded, "base64"));
  }
  if (expectedLength !== undefined && out.length !== expectedLength) {
    throw new Error(
      `Longitud base64 inválida: se esperaban ${expectedLength} bytes y se recibieron ${out.length}.`
    );
  }
  return out;
}

function getRandomBytes(length: number): Uint8Array {
  if (typeof globalThis.crypto?.getRandomValues !== "function") {
    throw new Error("Web Crypto CSPRNG no disponible en este entorno.");
  }
  const out = new Uint8Array(length);
  globalThis.crypto.getRandomValues(out);
  return out;
}

/**
 * Genera un `preimage` aleatorio de exactamente 32 bytes usando Web Crypto CSPRNG (`UI-FLOW-001`).
 */
export function generatePreimage(): Uint8Array {
  return getRandomBytes(PREIMAGE_BYTE_LENGTH);
}

/**
 * Calcula SHA-256 sobre bytes arbitrarios (síncrono, vía @noble/hashes/sha2).
 */
export function computeSha256(data: Uint8Array): Uint8Array {
  return sha256(data);
}

/**
 * Calcula el compromiso público `0x...` de 32 bytes (SHA-256) idéntico a `CambalacheHTLC.sol` y Rust `sha2::Sha256`.
 */
export function computeSha256Hex(data: Uint8Array): `0x${string}` {
  return bytesToPrefixedHex(sha256(data));
}

/**
 * Verificación asíncrona independiente mediante Web Crypto SubtleCrypto SHA-256.
 */
export async function computeSha256WebCrypto(data: Uint8Array): Promise<Uint8Array> {
  const copy = new Uint8Array(data.byteLength);
  copy.set(data);
  const digest = await globalThis.crypto.subtle.digest("SHA-256", copy);
  return new Uint8Array(digest);
}

/**
 * Divide un secreto de 32 bytes en `totalParties` fragmentos XSS (n-de-n, por defecto n = 3),
 * exactamente compatible con `cambalache-mpc::split_xss` (`UI-FLOW-001`).
 *
 * Genera `n - 1` fragmentos uniformemente aleatorios y calcula el último como:
 * `X_{n-1} = X ^ X_0 ^ ... ^ X_{n-2}`.
 */
export function splitXss(
  secret: Uint8Array,
  totalParties = 3,
  randomBytesProvider: (length: number) => Uint8Array = getRandomBytes
): XssShare[] {
  if (secret.length !== PREIMAGE_BYTE_LENGTH) {
    throw new Error(
      `El secreto debe medir exactamente ${PREIMAGE_BYTE_LENGTH} bytes.`
    );
  }
  if (!Number.isInteger(totalParties) || totalParties < 2 || totalParties > 255) {
    throw new Error("totalParties debe ser un entero entre 2 y 255.");
  }

  const acc = new Uint8Array(secret);
  const shares: XssShare[] = [];

  try {
    for (let partyId = 0; partyId < totalParties - 1; partyId += 1) {
      const shareBytes = randomBytesProvider(PREIMAGE_BYTE_LENGTH);
      if (shareBytes.length !== PREIMAGE_BYTE_LENGTH) {
        throw new Error(
          `El generador devolvió ${shareBytes.length} bytes; se esperaban ${PREIMAGE_BYTE_LENGTH}.`
        );
      }
      const copy = new Uint8Array(shareBytes);
      for (let i = 0; i < PREIMAGE_BYTE_LENGTH; i += 1) {
        acc[i] = (acc[i] ?? 0) ^ (copy[i] ?? 0);
      }
      shares.push({
        partyId,
        totalParties,
        bytes: copy,
      });
    }

    shares.push({
      partyId: totalParties - 1,
      totalParties,
      bytes: new Uint8Array(acc),
    });
  } finally {
    wipeBytes(acc);
  }

  return shares;
}

/**
 * Reconstruye un secreto de 32 bytes a partir de los `n` fragmentos XSS (`0..n-1`) sin duplicados,
 * exactamente compatible con `cambalache-mpc::reconstruct_xss`.
 */
export function reconstructXss(shares: readonly XssShare[]): Uint8Array {
  if (shares.length === 0) {
    throw new Error("Se requiere al menos un fragmento para reconstruir.");
  }

  const expectedN = shares[0]?.totalParties ?? 0;
  if (!Number.isInteger(expectedN) || expectedN < 2) {
    throw new Error("Número total de partes inválido.");
  }

  const seen = new Array<boolean>(expectedN).fill(false);
  const acc = new Uint8Array(PREIMAGE_BYTE_LENGTH);

  for (const share of shares) {
    if (share.totalParties !== expectedN) {
      wipeBytes(acc);
      throw new Error("Cantidad inconsistente de partes entre fragmentos.");
    }
    if (!Number.isInteger(share.partyId) || share.partyId < 0 || share.partyId >= expectedN) {
      wipeBytes(acc);
      throw new Error(`partyId fuera de rango: ${share.partyId}.`);
    }
    if (share.bytes.length !== PREIMAGE_BYTE_LENGTH) {
      wipeBytes(acc);
      throw new Error("Cada fragmento debe medir exactamente 32 bytes.");
    }
    if (seen[share.partyId]) {
      wipeBytes(acc);
      throw new Error(`partyId duplicado: ${share.partyId}.`);
    }
    seen[share.partyId] = true;
    for (let i = 0; i < PREIMAGE_BYTE_LENGTH; i += 1) {
      acc[i] = (acc[i] ?? 0) ^ (share.bytes[i] ?? 0);
    }
  }

  if (shares.length !== expectedN || seen.some((present) => !present)) {
    wipeBytes(acc);
    throw new Error(
      `Fragmentos insuficientes: se esperaban ${expectedN} y se recibieron ${shares.length}.`
    );
  }

  return acc;
}

/**
 * Construye el contexto HKDF-SHA256 exacto acordado con `cambalache-ahb-node`:
 * `UTF8("cambalache-ahb-share-v1|" + dealId + "|" + partyId)`
 */
export function buildE2eeHkdfInfo(dealId: string, partyId: number): Uint8Array {
  if (!dealId || dealId.trim().length === 0) {
    throw new Error("dealId no puede estar vacío.");
  }
  if (!Number.isInteger(partyId) || partyId < 0 || partyId > 255) {
    throw new Error("partyId debe estar entre 0 y 255.");
  }
  return new TextEncoder().encode(`${E2EE_INFO_PREFIX}${dealId}|${partyId}`);
}

/**
 * Deriva la clave simétrica de 32 bytes para ChaCha20-Poly1305 usando:
 * `HKDF-SHA256(ikm = X25519_shared_secret, salt = "", info = "cambalache-ahb-share-v1|<dealId>|<partyId>", len = 32)`
 */
export function deriveShareAeadKey(
  sharedSecret: Uint8Array,
  dealId: string,
  partyId: number
): Uint8Array {
  if (sharedSecret.length !== X25519_KEY_BYTE_LENGTH) {
    throw new Error("El secreto compartido X25519 debe medir 32 bytes.");
  }
  const info = buildE2eeHkdfInfo(dealId, partyId);
  // Salt vacío (RFC 5869: 0 bytes equivalentes a None / HashLen ceros en Rust `hkdf::Hkdf::<Sha256>::new(None, ikm)`).
  return hkdf(sha256, sharedSecret, new Uint8Array(0), info, 32);
}

/**
 * Genera un par de claves X25519 efímero para pruebas locales / nodos simulados.
 */
export function generateX25519Keypair(): {
  privateKey: Uint8Array;
  publicKey: Uint8Array;
  publicKeyHex: string;
} {
  const privateKey = x25519.utils.randomPrivateKey();
  const publicKey = x25519.getPublicKey(privateKey);
  return {
    privateKey,
    publicKey,
    publicKeyHex: bytesToHexPlain(publicKey),
  };
}

export interface EncryptShareEnvelopeParams {
  shareBytes: Uint8Array;
  nodeX25519Pubkey: string | Uint8Array;
  dealId: string;
  partyId: number;
  /** Solo para vectores deterministas en pruebas; en producción se genera con CSPRNG. */
  ephemeralPrivkey?: Uint8Array;
  /** Solo para vectores deterministas en pruebas; en producción se genera con CSPRNG. */
  nonce?: Uint8Array;
}

/**
 * Cifra un fragmento XSS de 32 bytes extremo a extremo hacia un nodo AHB específico (`UI-FLOW-001`):
 * `X25519` + `HKDF-SHA256` (salt vacío, `info = "cambalache-ahb-share-v1|<dealId>|<partyId>"`) + `ChaCha20-Poly1305` (nonce de 12 bytes).
 *
 * Interoperable 1:1 con Rust (`x25519-dalek` + `hkdf` + `chacha20poly1305`).
 */
export function encryptShareEnvelope(
  params: EncryptShareEnvelopeParams
): ShareEnvelope {
  if (params.shareBytes.length !== PREIMAGE_BYTE_LENGTH) {
    throw new Error(
      `El fragmento a cifrar debe medir exactamente ${PREIMAGE_BYTE_LENGTH} bytes.`
    );
  }

  const nodePubkeyBytes =
    typeof params.nodeX25519Pubkey === "string"
      ? hexToBytesFlexible(params.nodeX25519Pubkey, X25519_KEY_BYTE_LENGTH)
      : new Uint8Array(params.nodeX25519Pubkey);

  if (nodePubkeyBytes.length !== X25519_KEY_BYTE_LENGTH) {
    throw new Error("La clave pública X25519 del nodo debe medir 32 bytes.");
  }

  const ownEphemeral = !params.ephemeralPrivkey;
  const ephemeralPriv = params.ephemeralPrivkey
    ? new Uint8Array(params.ephemeralPrivkey)
    : x25519.utils.randomPrivateKey();

  if (ephemeralPriv.length !== X25519_KEY_BYTE_LENGTH) {
    throw new Error("La clave privada efímera X25519 debe medir 32 bytes.");
  }

  const nonce = params.nonce
    ? new Uint8Array(params.nonce)
    : getRandomBytes(CHACHA20_NONCE_BYTE_LENGTH);

  if (nonce.length !== CHACHA20_NONCE_BYTE_LENGTH) {
    throw new Error("El nonce ChaCha20-Poly1305 debe medir 12 bytes.");
  }

  const ephemeralPub = x25519.getPublicKey(ephemeralPriv);
  const sharedSecret = x25519.getSharedSecret(ephemeralPriv, nodePubkeyBytes);
  const aeadKey = deriveShareAeadKey(sharedSecret, params.dealId, params.partyId);

  try {
    const cipher = chacha20poly1305(aeadKey, nonce);
    const ciphertext = cipher.encrypt(params.shareBytes);

    return {
      e2eeEphemeralPubkey: bytesToHexPlain(ephemeralPub),
      nonce: bytesToHexPlain(nonce),
      ciphertext: bytesToHexPlain(ciphertext),
      e2eeEphemeralPubkeyBase64: bytesToBase64(ephemeralPub),
      nonceBase64: bytesToBase64(nonce),
      ciphertextBase64: bytesToBase64(ciphertext),
    };
  } finally {
    wipeBytes(sharedSecret);
    wipeBytes(aeadKey);
    if (ownEphemeral) {
      wipeBytes(ephemeralPriv);
    }
  }
}

export interface DecryptShareEnvelopeParams {
  envelope: Pick<ShareEnvelope, "e2eeEphemeralPubkey" | "nonce" | "ciphertext">;
  nodeX25519Privkey: string | Uint8Array;
  dealId: string;
  partyId: number;
  encoding?: "hex" | "base64";
}

/**
 * Descifra un sobre E2EE producido por `encryptShareEnvelope` (y/o su contraparte Rust).
 * Se usa en pruebas de roundtrip/interoperabilidad y en el simulador local de nodos AHB.
 */
export function decryptShareEnvelope(
  params: DecryptShareEnvelopeParams
): Uint8Array {
  const encoding = params.encoding ?? "hex";
  const decode =
    encoding === "base64" ? base64ToBytes : hexToBytesFlexible;

  const nodePrivBytes =
    typeof params.nodeX25519Privkey === "string"
      ? hexToBytesFlexible(params.nodeX25519Privkey, X25519_KEY_BYTE_LENGTH)
      : new Uint8Array(params.nodeX25519Privkey);

  if (nodePrivBytes.length !== X25519_KEY_BYTE_LENGTH) {
    throw new Error("La clave privada X25519 del nodo debe medir 32 bytes.");
  }

  const ephemeralPubBytes = decode(
    params.envelope.e2eeEphemeralPubkey,
    X25519_KEY_BYTE_LENGTH
  );
  const nonceBytes = decode(params.envelope.nonce, CHACHA20_NONCE_BYTE_LENGTH);
  const ciphertextBytes = decode(params.envelope.ciphertext);

  const sharedSecret = x25519.getSharedSecret(nodePrivBytes, ephemeralPubBytes);
  const aeadKey = deriveShareAeadKey(sharedSecret, params.dealId, params.partyId);

  try {
    const cipher = chacha20poly1305(aeadKey, nonceBytes);
    const plaintext = cipher.decrypt(ciphertextBytes);
    if (plaintext.length !== PREIMAGE_BYTE_LENGTH) {
      wipeBytes(plaintext);
      throw new Error("El fragmento descifrado no mide 32 bytes.");
    }
    return plaintext;
  } finally {
    wipeBytes(sharedSecret);
    wipeBytes(aeadKey);
  }
}

/**
 * Flujo local completo de `UI-FLOW-001` en el navegador:
 * 1. Genera un `preimage` de 32 bytes con CSPRNG (jamás sale en claro del navegador).
 * 2. Calcula su compromiso público `hashlock = SHA-256(preimage)`.
 * 3. Divide el secreto por XSS en `nodes.length` fragmentos (3 en v1).
 * 4. Cifra cada fragmento E2EE con la clave pública `X25519` del nodo AHB destino.
 * 5. Borra inmediatamente de memoria el `preimage` y los fragmentos en claro.
 */
export function prepareEncryptedSharesForDeal(params: {
  dealId: string;
  nodes: ReadonlyArray<{ partyId: number; x25519Pubkey: string }>;
}): PreparedLocalSecretBundle {
  const orderedNodes = [...params.nodes].sort((a, b) => a.partyId - b.partyId);
  if (orderedNodes.length < 2) {
    throw new Error("Se requieren al menos 2 nodos temporales para dividir el secreto.");
  }

  const preimage = generatePreimage();
  const shares = splitXss(preimage, orderedNodes.length);

  try {
    const hashlockHex = computeSha256Hex(preimage);
    const envelopes: EncryptedDealSharePacket[] = orderedNodes.map((node, index) => {
      const share = shares[index];
      if (!share || share.partyId !== node.partyId) {
        throw new Error(`Falta el nodo temporal con índice ${index}.`);
      }
      const envelope = encryptShareEnvelope({
        shareBytes: share.bytes,
        nodeX25519Pubkey: node.x25519Pubkey,
        dealId: params.dealId,
        partyId: node.partyId,
      });
      return {
        partyId: node.partyId,
        envelope,
      };
    });

    return {
      hashlockHex,
      envelopes,
    };
  } finally {
    wipeBytes(preimage);
    for (const share of shares) {
      wipeBytes(share.bytes);
    }
  }
}

/**
 * Mensaje canónico EIP-191 que autentica cada sobre E2EE ante su nodo **AHB**.
 *
 * Paridad exacta con `canonical_share_auth_message` (`crates/cambalache-ahb-node/src/types.rs`):
 * `cambalache-ahb-share-auth-v1|<dealId>|<partyId>|<leg>|0x<hashlock>|0x<sha256(eph || nonce || ct)>`.
 * Firma solo el resumen del sobre cifrado: nunca el secreto ni el fragmento en claro.
 */
export function buildShareAuthMessage(params: {
  dealId: string;
  partyId: number;
  leg: "A" | "B";
  hashlockHex: string;
  envelope: Pick<ShareEnvelope, "e2eeEphemeralPubkey" | "nonce" | "ciphertext">;
}): string {
  const eph = hexToBytesFlexible(params.envelope.e2eeEphemeralPubkey, 32);
  const nonce = hexToBytesFlexible(params.envelope.nonce, 12);
  const ct = hexToBytesFlexible(params.envelope.ciphertext);
  const joined = new Uint8Array(eph.length + nonce.length + ct.length);
  joined.set(eph, 0);
  joined.set(nonce, eph.length);
  joined.set(ct, eph.length + nonce.length);
  const envHash = bytesToHexPlain(sha256(joined));
  const hashlock = params.hashlockHex.replace(/^0x/i, "").toLowerCase();
  return `cambalache-ahb-share-auth-v1|${params.dealId}|${params.partyId}|${params.leg}|0x${hashlock}|0x${envHash}`;
}
