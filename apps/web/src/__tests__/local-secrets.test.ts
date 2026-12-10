import { x25519 } from "@noble/curves/ed25519";
import { describe, expect, it } from "vitest";
import {
  bytesToHexPlain,
  bytesToPrefixedHex,
  computeSha256,
  computeSha256Hex,
  computeSha256WebCrypto,
  decryptShareEnvelope,
  deriveShareAeadKey,
  encryptShareEnvelope,
  generatePreimage,
  generateX25519Keypair,
  hexToBytesFlexible,
  prepareEncryptedSharesForDeal,
  reconstructXss,
  splitXss,
} from "../crypto/local-secrets";

describe("Criptografía local en navegador: XSS n-de-n, SHA-256 y E2EE (UI-FLOW-001)", () => {
  it("genera preimages de 32 bytes y coincide byte a byte entre @noble/hashes y Web Crypto SHA-256", async () => {
    const preimage = generatePreimage();
    expect(preimage).toHaveLength(32);

    const nobleDigest = computeSha256(preimage);
    const webCryptoDigest = await computeSha256WebCrypto(preimage);
    expect(bytesToHexPlain(nobleDigest)).toBe(bytesToHexPlain(webCryptoDigest));
    expect(computeSha256Hex(preimage)).toBe(bytesToPrefixedHex(webCryptoDigest));
  });

  it("divide y reconstruye secretos por XSS (3 fragmentos) exactamente igual que cambalache-mpc", () => {
    const vectors = [
      new Uint8Array(32).fill(0x00),
      new Uint8Array(32).fill(0xff),
      generatePreimage(),
    ];

    for (const secret of vectors) {
      const shares = splitXss(secret, 3);
      expect(shares).toHaveLength(3);
      expect(shares.map((s) => s.partyId)).toEqual([0, 1, 2]);

      // Ningún subconjunto menor a 3 puede reconstruir el secreto
      expect(() => reconstructXss(shares.slice(0, 2))).toThrow(
        /Fragmentos insuficientes/i
      );
      expect(() => reconstructXss([shares[0]!, shares[0]!, shares[1]!])).toThrow(
        /duplicado/i
      );

      // Reconstrucción exacta independiente del orden
      const reconstructed = reconstructXss([shares[2]!, shares[0]!, shares[1]!]);
      expect(bytesToHexPlain(reconstructed)).toBe(bytesToHexPlain(secret));

      // Corrupción de 1 solo bit cambia el digest SHA-256
      const tampered = shares.map((s) => ({
        ...s,
        bytes: new Uint8Array(s.bytes),
      }));
      tampered[1]!.bytes[0] = (tampered[1]!.bytes[0] ?? 0) ^ 0x01;
      const wrongSecret = reconstructXss(tampered);
      expect(computeSha256Hex(wrongSecret)).not.toBe(computeSha256Hex(secret));
    }
  });

  it("cifra y descifra sobres E2EE (X25519 + HKDF-SHA256 + ChaCha20-Poly1305) en hex y base64, rechazando alteraciones", () => {
    const nodeKeypair = generateX25519Keypair();
    const shareBytes = generatePreimage();
    const dealId = "trato-e2ee-test-01";
    const partyId = 2;

    const envelope = encryptShareEnvelope({
      shareBytes,
      nodeX25519Pubkey: nodeKeypair.publicKeyHex,
      dealId,
      partyId,
    });

    expect(envelope.e2eeEphemeralPubkey).toMatch(/^[0-9a-f]{64}$/);
    expect(envelope.nonce).toMatch(/^[0-9a-f]{24}$/);
    expect(envelope.ciphertext).toMatch(/^[0-9a-f]{96}$/); // 32 bytes share + 16 bytes tag Poly1305

    // El ciphertext no contiene el fragmento en claro
    expect(envelope.ciphertext).not.toContain(bytesToHexPlain(shareBytes));

    // Roundtrip en hex
    const decryptedHex = decryptShareEnvelope({
      envelope,
      nodeX25519Privkey: nodeKeypair.privateKey,
      dealId,
      partyId,
      encoding: "hex",
    });
    expect(bytesToHexPlain(decryptedHex)).toBe(bytesToHexPlain(shareBytes));

    // Roundtrip en base64
    const decryptedBase64 = decryptShareEnvelope({
      envelope: {
        e2eeEphemeralPubkey: envelope.e2eeEphemeralPubkeyBase64,
        nonce: envelope.nonceBase64,
        ciphertext: envelope.ciphertextBase64,
      },
      nodeX25519Privkey: nodeKeypair.privateKey,
      dealId,
      partyId,
      encoding: "base64",
    });
    expect(bytesToHexPlain(decryptedBase64)).toBe(bytesToHexPlain(shareBytes));

    // Contexto HKDF equivocado (dealId o partyId) debe fallar autenticación Poly1305
    expect(() =>
      decryptShareEnvelope({
        envelope,
        nodeX25519Privkey: nodeKeypair.privateKey,
        dealId: "trato-otro",
        partyId,
      })
    ).toThrow();

    expect(() =>
      decryptShareEnvelope({
        envelope,
        nodeX25519Privkey: nodeKeypair.privateKey,
        dealId,
        partyId: 0,
      })
    ).toThrow();

    // Alteración de 1 bit en el ciphertext debe fallar Poly1305
    const flippedByte = (
      Number.parseInt(envelope.ciphertext.slice(0, 2), 16) ^ 0x01
    )
      .toString(16)
      .padStart(2, "0");
    expect(() =>
      decryptShareEnvelope({
        envelope: {
          ...envelope,
          ciphertext: `${flippedByte}${envelope.ciphertext.slice(2)}`,
        },
        nodeX25519Privkey: nodeKeypair.privateKey,
        dealId,
        partyId,
      })
    ).toThrow();
  });

  it("produce un vector determinista reproducible para cotejar 1:1 con Rust (cambalache-ahb-node)", () => {
    const dealId = "deal-interop-v1";
    const partyId = 1;
    const nodePrivkey = hexToBytesFlexible(
      "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20",
      32
    );
    const ephemeralPrivkey = hexToBytesFlexible(
      "2122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f40",
      32
    );
    const nonce = hexToBytesFlexible("000102030405060708090a0b", 12);
    const shareBytes = hexToBytesFlexible(
      "a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf",
      32
    );

    const nodePubkey = x25519.getPublicKey(nodePrivkey);
    const sharedSecret = x25519.getSharedSecret(ephemeralPrivkey, nodePubkey);
    const aeadKey = deriveShareAeadKey(sharedSecret, dealId, partyId);

    const envelope = encryptShareEnvelope({
      shareBytes,
      nodeX25519Pubkey: nodePubkey,
      dealId,
      partyId,
      ephemeralPrivkey,
      nonce,
    });

    // Vector determinista verificado independientemente contra OpenSSL (RFC 7748 / RFC 5869 / RFC 8439)
    // para validación cruzada 1:1 con Rust (`x25519-dalek` + `hkdf` + `chacha20poly1305`).
    expect(bytesToHexPlain(nodePubkey)).toBe(
      "07a37cbc142093c8b755dc1b10e86cb426374ad16aa853ed0bdfc0b2b86d1c7c"
    );
    expect(envelope.e2eeEphemeralPubkey).toBe(
      "5869aff450549732cbaaed5e5df9b30a6da31cb0e5742bad5ad4a1a768f1a67b"
    );
    expect(bytesToHexPlain(sharedSecret)).toBe(
      "a84dc7c3c8f058b1b2dc4cd1e9b5dc0a7987f88b6a9564cde3391fc421159e77"
    );
    expect(bytesToHexPlain(aeadKey)).toBe(
      "13179601c488221e86e69cf91fe884bde575c92685f4834cee96e422de55b230"
    );
    expect(envelope.nonce).toBe("000102030405060708090a0b");
    expect(envelope.ciphertext).toBe(
      "78c3bed11899a36fdd53b647de206b72a10bb732972f5bbbf012043fc2ce39c25635becb1428a1db0f4e652c6c7b70ad"
    );
    expect(envelope.e2eeEphemeralPubkeyBase64).toBe(
      "WGmv9FBUlzLLqu1eXfmzCm2jHLDldCutWtShp2jxpns="
    );
    expect(envelope.nonceBase64).toBe("AAECAwQFBgcICQoL");
    expect(envelope.ciphertextBase64).toBe(
      "eMO+0RiZo2/dU7ZH3iBrcqELtzKXL1u78BIEP8LOOcJWNb7LFCih2w9OZSxse3Ct"
    );

    const recovered = decryptShareEnvelope({
      envelope,
      nodeX25519Privkey: nodePrivkey,
      dealId,
      partyId,
      encoding: "hex",
    });
    expect(bytesToHexPlain(recovered)).toBe(bytesToHexPlain(shareBytes));
  });

  it("prepareEncryptedSharesForDeal entrega solo compromiso público y sobres cifrados reconstruibles por los 3 nodos", () => {
    const dealId = "trato-bundle-01";
    const keypairs = [0, 1, 2].map(() => generateX25519Keypair());

    const bundle = prepareEncryptedSharesForDeal({
      dealId,
      nodes: keypairs.map((kp, partyId) => ({
        partyId,
        x25519Pubkey: kp.publicKeyHex,
      })),
    });

    expect(bundle.hashlockHex).toMatch(/^0x[0-9a-f]{64}$/);
    expect(bundle.envelopes).toHaveLength(3);
    // El paquete retornado no expone ninguna propiedad de secreto en claro
    expect("preimage" in bundle).toBe(false);

    const decryptedShares = bundle.envelopes.map((item) => ({
      partyId: item.partyId,
      totalParties: 3,
      bytes: decryptShareEnvelope({
        envelope: item.envelope,
        nodeX25519Privkey: keypairs[item.partyId]!.privateKey,
        dealId,
        partyId: item.partyId,
      }),
    }));

    const reconstructed = reconstructXss(decryptedShares);
    expect(computeSha256Hex(reconstructed)).toBe(bundle.hashlockHex);
  });
});
