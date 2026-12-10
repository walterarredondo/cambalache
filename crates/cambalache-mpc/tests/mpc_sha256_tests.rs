use rand::RngCore;
use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use cambalache_mpc::{
    gates, reconstruct_xss, run_local_mpc_verification, split_xss, verify_preimage_hash,
    BeaverTriple32, InMemoryMeshTransport, MpcError, MpcSha256Engine, OfflineDealerTripleProvider,
    Preimage, TripleProvider, XssShare, SHA256_REQUIRED_ROUNDS, SHA256_REQUIRED_TRIPLES,
};

fn sha256_ref(bytes: &[u8; 32]) -> [u8; 32] {
    let digest = Sha256::digest(bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn xor_u32_shares(vals: &[u32]) -> u32 {
    vals.iter().copied().fold(0u32, |acc, v| acc ^ v)
}

#[test]
fn xss_split_and_reconstruct_validations() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0001);
    let secret = Preimage::random(&mut rng);

    // n < 2 debe rechazarse.
    assert_eq!(
        split_xss(&secret, 0, &mut rng),
        Err(MpcError::InvalidPartyCount(0))
    );
    assert_eq!(
        split_xss(&secret, 1, &mut rng),
        Err(MpcError::InvalidPartyCount(1))
    );
    assert_eq!(reconstruct_xss(&[]), Err(MpcError::EmptyShares));

    // Reconstrucción válida para n = 2, 3, 5, 7 incluso en orden permutado.
    for n in [2u8, 3, 5, 7] {
        let mut shares = split_xss(&secret, n, &mut rng).expect("split_xss debe funcionar");
        assert_eq!(shares.len(), n as usize);

        let reconstructed = reconstruct_xss(&shares).expect("reconstruct_xss debe funcionar");
        assert_eq!(reconstructed, secret);

        // Orden invertido también debe reconstruir exactamente.
        shares.reverse();
        let reconstructed_rev =
            reconstruct_xss(&shares).expect("reconstruct_xss permutado debe funcionar");
        assert_eq!(reconstructed_rev, secret);

        // Menos de n fragmentos deben fallar.
        let subset = &shares[..shares.len() - 1];
        assert_eq!(
            reconstruct_xss(subset),
            Err(MpcError::InsufficientShares {
                expected: n,
                received: (n - 1) as usize,
            })
        );
    }

    // Duplicados deben rechazarse.
    let shares = split_xss(&secret, 3, &mut rng).unwrap();
    let dup = vec![shares[0].clone(), shares[1].clone(), shares[1].clone()];
    assert_eq!(reconstruct_xss(&dup), Err(MpcError::DuplicatePartyId(1)));

    // total_parties inconsistente debe rechazarse.
    let shares_2 = split_xss(&secret, 2, &mut rng).unwrap();
    let mixed = vec![shares[0].clone(), shares_2[1].clone()];
    assert_eq!(
        reconstruct_xss(&mixed),
        Err(MpcError::InconsistentPartyCount {
            expected: 3,
            got: 2
        })
    );

    // party_id fuera de rango al construir XssShare debe rechazarse.
    assert_eq!(
        XssShare::new(3, 3, [0u8; 32]),
        Err(MpcError::InvalidPartyId {
            party_id: 3,
            total_parties: 3
        })
    );
}

#[test]
fn local_linear_gates_match_plaintext() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0002);
    let n = 3usize;

    for _ in 0..32 {
        let x = rng.next_u32();
        let y = rng.next_u32();
        let k = rng.next_u32();

        let mut xs = vec![0u32; n];
        let mut ys = vec![0u32; n];
        let mut x_acc = x;
        let mut y_acc = y;
        for i in 0..(n - 1) {
            xs[i] = rng.next_u32();
            ys[i] = rng.next_u32();
            x_acc ^= xs[i];
            y_acc ^= ys[i];
        }
        xs[n - 1] = x_acc;
        ys[n - 1] = y_acc;

        let xor_res: Vec<u32> = (0..n).map(|i| gates::xor(xs[i], ys[i])).collect();
        assert_eq!(xor_u32_shares(&xor_res), x ^ y);

        let xor_k_res: Vec<u32> = (0..n)
            .map(|i| gates::xor_const(xs[i], k, i as u8))
            .collect();
        assert_eq!(xor_u32_shares(&xor_k_res), x ^ k);

        let not_res: Vec<u32> = (0..n).map(|i| gates::not(xs[i], i as u8)).collect();
        assert_eq!(xor_u32_shares(&not_res), !x);

        let rotr_res: Vec<u32> = (0..n).map(|i| gates::rotr(xs[i], 13)).collect();
        assert_eq!(xor_u32_shares(&rotr_res), x.rotate_right(13));

        let shr_res: Vec<u32> = (0..n).map(|i| gates::shr(xs[i], 10)).collect();
        assert_eq!(xor_u32_shares(&shr_res), x >> 10);

        let cs0: Vec<u32> = (0..n).map(|i| gates::cap_sigma0(xs[i])).collect();
        assert_eq!(
            xor_u32_shares(&cs0),
            x.rotate_right(2) ^ x.rotate_right(13) ^ x.rotate_right(22)
        );

        let cs1: Vec<u32> = (0..n).map(|i| gates::cap_sigma1(xs[i])).collect();
        assert_eq!(
            xor_u32_shares(&cs1),
            x.rotate_right(6) ^ x.rotate_right(11) ^ x.rotate_right(25)
        );

        let s0: Vec<u32> = (0..n).map(|i| gates::sigma0(xs[i])).collect();
        assert_eq!(
            xor_u32_shares(&s0),
            x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
        );

        let s1: Vec<u32> = (0..n).map(|i| gates::sigma1(xs[i])).collect();
        assert_eq!(
            xor_u32_shares(&s1),
            x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
        );
    }
}

#[tokio::test]
async fn kogge_stone_add32_edge_cases_and_exact_cost() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0003);
    let cases: &[(u32, u32)] = &[
        (0, 0),
        (0, 1),
        (1, 0),
        (u32::MAX, 1),
        (u32::MAX, u32::MAX),
        (0x8000_0000, 0x8000_0000),
        (0x7FFF_FFFF, 1),
        (0xAAAA_AAAA, 0x5555_5555),
        (0x1234_5678, 0x9ABC_DEF0),
        (0xFFFF_0000, 0x0001_0000),
    ];

    for &(x, y) in cases {
        let n = 3u8;
        let mut x_shares = vec![0u32; n as usize];
        let mut y_shares = vec![0u32; n as usize];
        let mut xa = x;
        let mut ya = y;
        for i in 0..(n as usize - 1) {
            x_shares[i] = rng.next_u32();
            y_shares[i] = rng.next_u32();
            xa ^= x_shares[i];
            ya ^= y_shares[i];
        }
        x_shares[n as usize - 1] = xa;
        y_shares[n as usize - 1] = ya;

        let (transports, observer) = InMemoryMeshTransport::new_mesh(n).unwrap();
        let providers = OfflineDealerTripleProvider::generate(n, 10, &mut rng).unwrap();

        let mut handles = Vec::new();
        for (((xi, yi), mut transport), mut provider) in x_shares
            .into_iter()
            .zip(y_shares)
            .zip(transports)
            .zip(providers)
        {
            handles.push(tokio::spawn(async move {
                let mut engine = MpcSha256Engine::new(&mut transport, &mut provider);
                let z = engine.add32(xi, yi).await?;
                Ok::<(u32, usize), MpcError>((z, provider.remaining()))
            }));
        }

        let mut z_shares = Vec::new();
        for handle in handles {
            let (zi, remaining) = handle.await.unwrap().unwrap();
            assert_eq!(
                remaining, 0,
                "cada add32 debe consumir exactamente 10 triples"
            );
            z_shares.push(zi);
        }

        assert_eq!(
            xor_u32_shares(&z_shares),
            x.wrapping_add(y),
            "fallo en Kogge-Stone add32 para {x:#010x} + {y:#010x}"
        );
        assert_eq!(
            observer.metrics().rounds_completed,
            6,
            "Kogge-Stone add32 debe ejecutarse exactamente en 6 rondas multiplicativas"
        );
    }
}

#[tokio::test]
async fn sha256_mpc_matches_reference_for_known_and_50_random_vectors_across_n_2_3_5() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0004);

    // Vectores deterministas conocidos (todo ceros, todo 0xFF, secuencia y digest conocido).
    let mut seq = [0u8; 32];
    for (i, byte) in seq.iter_mut().enumerate() {
        *byte = i as u8;
    }
    let ascii_vec: [u8; 32] = *b"cambalache-ahb-sha256-test-vec01";
    let empty_sha_as_preimage = {
        let d = Sha256::digest([]);
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&d);
        arr
    };

    let known_vectors: Vec<[u8; 32]> = vec![
        [0x00; 32],
        [0xFF; 32],
        [0xAA; 32],
        [0x55; 32],
        seq,
        ascii_vec,
        empty_sha_as_preimage,
    ];

    for n in [2u8, 3, 5] {
        for raw in &known_vectors {
            let preimage = Preimage::new(*raw);
            let expected = sha256_ref(raw);
            assert_eq!(preimage.sha256(), expected);

            let shares = split_xss(&preimage, n, &mut rng).unwrap();
            let report = run_local_mpc_verification(shares, expected, &mut rng, false)
                .await
                .unwrap();

            assert!(
                report.verified,
                "falló verificación para vector conocido con n={n}"
            );
            assert_eq!(report.computed_digest, expected);
            assert!(report.per_party_verified.iter().all(|&v| v));
        }

        // 50 preimages aleatorios para cada n in {2, 3, 5}.
        for iter in 0..50 {
            let preimage = Preimage::random(&mut rng);
            let expected = preimage.sha256();
            let shares = split_xss(&preimage, n, &mut rng).unwrap();

            let report = run_local_mpc_verification(shares, expected, &mut rng, false)
                .await
                .unwrap();

            assert!(
                report.verified,
                "falló verificación aleatoria iter={iter} con n={n}"
            );
            assert_eq!(report.computed_digest, expected);
        }
    }
}

#[tokio::test]
async fn single_bit_tamper_in_any_share_returns_ok_false() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0005);
    let preimage = Preimage::random(&mut rng);
    let expected = preimage.sha256();
    let n = 3u8;

    for target_party in 0..n {
        for bit_pos in [0usize, 127, 255] {
            let mut shares = split_xss(&preimage, n, &mut rng).unwrap();
            shares[target_party as usize].flip_bit(bit_pos).unwrap();

            let (transports, _observer) = InMemoryMeshTransport::new_mesh(n).unwrap();
            let providers = OfflineDealerTripleProvider::generate_for_sha256(n, &mut rng).unwrap();

            let mut handles = Vec::new();
            for ((share, mut transport), mut provider) in
                shares.into_iter().zip(transports).zip(providers)
            {
                handles.push(tokio::spawn(async move {
                    verify_preimage_hash(&share, &expected, &mut transport, &mut provider).await
                }));
            }

            for handle in handles {
                let res = handle.await.unwrap();
                assert_eq!(
                    res,
                    Ok(false),
                    "corrupción de bit {bit_pos} en nodo {target_party} debe devolver Ok(false)"
                );
            }
        }
    }
}

#[tokio::test]
async fn privacy_subset_cannot_reconstruct_and_transcript_hides_preimage() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0006);
    let n = 3u8;

    // Secreto con patrón reconocible para comprobar que jamás aparece en claro en la red.
    let raw_secret: [u8; 32] = [
        0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44, 0xCA, 0xFE, 0xBA, 0xBE, 0x55, 0x66, 0x77,
        0x88, 0x90, 0xAB, 0xCD, 0xEF, 0xFE, 0xDC, 0xBA, 0x98, 0x13, 0x37, 0x42, 0x24, 0xA1, 0xB2,
        0xC3, 0xD4,
    ];
    let preimage = Preimage::new(raw_secret);
    let expected = preimage.sha256();
    let shares = split_xss(&preimage, n, &mut rng).unwrap();

    // 1. Ningún subconjunto menor a n puede reconstruir el Preimage.
    assert!(matches!(
        reconstruct_xss(&shares[..2]),
        Err(MpcError::InsufficientShares {
            expected: 3,
            received: 2
        })
    ));

    // Secreto perfecto: dados n - 1 shares, cualquier secreto candidato arbitrario es consistente.
    let alternative_secret = Preimage::new([0x77; 32]);
    let mut forged_last = *alternative_secret.as_bytes();
    for s in &shares[..2] {
        for (dst, src) in forged_last.iter_mut().zip(s.as_bytes().iter()) {
            *dst ^= *src;
        }
    }
    let forged_share = XssShare::new(2, n, forged_last).unwrap();
    let forged_reconstructed =
        reconstruct_xss(&[shares[0].clone(), shares[1].clone(), forged_share]).unwrap();
    assert_eq!(forged_reconstructed, alternative_secret);

    // 2. Ejecutar MPC de SHA-256 capturando el transcript completo de red.
    let report_1 = run_local_mpc_verification(shares.clone(), expected, &mut rng, true)
        .await
        .unwrap();
    assert!(report_1.verified);
    assert_eq!(report_1.transcript.len(), SHA256_REQUIRED_ROUNDS as usize);

    // Última ronda (1606) abre exclusivamente el digest SHA-256 de 32 bytes.
    let last_round = report_1.transcript.last().unwrap();
    assert_eq!(last_round.round_id, SHA256_REQUIRED_ROUNDS - 1);
    let mut opened_digest = [0u8; 32];
    for p in &last_round.payloads {
        assert_eq!(p.len(), 32);
        for (dst, src) in opened_digest.iter_mut().zip(p.iter()) {
            *dst ^= *src;
        }
    }
    assert_eq!(opened_digest, expected);

    // En todas las 1_606 rondas de triples de Beaver (d_i, e_i), ningún mensaje individual
    // ni su XOR reconstruido (d, e) contiene el preimage ni bloques de 8 bytes del secreto.
    let secret_chunks_8: &[[u8; 8]] = raw_secret.as_chunks::<8>().0;
    for round in &report_1.transcript[..report_1.transcript.len() - 1] {
        let payload_len = round.payloads[0].len();
        assert_eq!(payload_len % 8, 0);

        let mut reconstructed_masked = vec![0u8; payload_len];
        for p in &round.payloads {
            assert_eq!(p.len(), payload_len);
            assert!(
                !p.windows(32).any(|w| w == raw_secret),
                "payload de nodo expuso el Preimage en la ronda {}",
                round.round_id
            );
            for chunk in secret_chunks_8 {
                assert!(
                    !p.windows(8).any(|w| w == chunk),
                    "payload de nodo expuso un bloque de 8 bytes del Preimage en la ronda {}",
                    round.round_id
                );
            }
            for (dst, src) in reconstructed_masked.iter_mut().zip(p.iter()) {
                *dst ^= *src;
            }
        }

        assert!(
            !reconstructed_masked.windows(32).any(|w| w == raw_secret),
            "los valores enmascarados (d, e) expusieron el Preimage en la ronda {}",
            round.round_id
        );
        for chunk in secret_chunks_8 {
            assert!(
                !reconstructed_masked.windows(8).any(|w| w == chunk),
                "los valores enmascarados (d, e) expusieron un bloque del Preimage en la ronda {}",
                round.round_id
            );
        }
    }

    // 3. Re-ejecutar el MISMO Preimage con nuevos triples independientes produce un transcript
    //    (d, e) completamente distinto (re-aleatorizado) pero el mismo digest final.
    let report_2 = run_local_mpc_verification(shares, expected, &mut rng, true)
        .await
        .unwrap();
    assert!(report_2.verified);
    assert_eq!(report_2.computed_digest, report_1.computed_digest);

    let mut differing_rounds = 0usize;
    for (r1, r2) in report_1.transcript[..report_1.transcript.len() - 1]
        .iter()
        .zip(report_2.transcript[..report_2.transcript.len() - 1].iter())
    {
        if r1.payloads != r2.payloads {
            differing_rounds += 1;
        }
    }
    assert_eq!(
        differing_rounds,
        (SHA256_REQUIRED_ROUNDS - 1) as usize,
        "cada ronda de Beaver debe re-enmascararse con aleatoriedad fresca"
    );
}

#[test]
fn debug_display_redaction_and_zeroize_mpc_sec_001() {
    let raw_preimage: [u8; 32] = [
        0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0, 0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32,
        0x10, 0x0F, 0x1E, 0x2D, 0x3C, 0x4B, 0x5A, 0x69, 0x78, 0x87, 0x96, 0xA5, 0xB4, 0xC3, 0xD2,
        0xE1, 0xF0,
    ];
    let mut preimage = Preimage::new(raw_preimage);
    let preimage_hex = hex::encode(raw_preimage);

    let dbg_preimage = format!("{preimage:?}");
    let disp_preimage = format!("{preimage}");
    assert!(dbg_preimage.contains("[REDACTED]"));
    assert!(disp_preimage.contains("[REDACTED]"));
    assert!(!dbg_preimage.to_lowercase().contains(&preimage_hex));
    for chunk in raw_preimage.as_chunks::<2>().0 {
        let sub = hex::encode(chunk);
        assert!(
            !dbg_preimage.to_lowercase().contains(&sub),
            "Debug de Preimage filtró fragmento hex {sub}: {dbg_preimage}"
        );
        assert!(
            !disp_preimage.to_lowercase().contains(&sub),
            "Display de Preimage filtró fragmento hex {sub}: {disp_preimage}"
        );
    }

    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0007);
    let mut shares = split_xss(&preimage, 3, &mut rng).unwrap();
    for share in &shares {
        let share_hex = hex::encode(share.as_bytes());
        let dbg_share = format!("{share:?}");
        let disp_share = format!("{share}");
        assert!(dbg_share.contains("[REDACTED]"));
        assert!(disp_share.contains("[REDACTED]"));
        assert!(!dbg_share.to_lowercase().contains(&share_hex));
        for chunk in share.as_bytes().as_chunks::<4>().0 {
            let sub = hex::encode(chunk);
            assert!(
                !dbg_share.to_lowercase().contains(&sub),
                "Debug de XssShare filtró fragmento hex {sub}: {dbg_share}"
            );
            assert!(
                !disp_share.to_lowercase().contains(&sub),
                "Display de XssShare filtró fragmento hex {sub}: {disp_share}"
            );
        }
    }

    let mut triple = BeaverTriple32::new(0xDEAD_BEEF, 0xCAFE_BABE, 0x8AA8_BA8E);
    let dbg_triple = format!("{triple:?}");
    let disp_triple = format!("{triple}");
    assert_eq!(dbg_triple, "BeaverTriple32([REDACTED])");
    assert_eq!(disp_triple, "BeaverTriple32([REDACTED])");
    assert!(!dbg_triple.to_lowercase().contains("deadbeef"));
    assert!(!dbg_triple.to_lowercase().contains("cafebabe"));

    let providers = OfflineDealerTripleProvider::generate(3, 4, &mut rng).unwrap();
    let dbg_provider = format!("{:?}", providers[0]);
    let disp_provider = format!("{}", providers[0]);
    assert!(dbg_provider.contains("[REDACTED]"));
    assert!(disp_provider.contains("[REDACTED]"));

    // Verificar borrado explícito vía Zeroize.
    preimage.zeroize();
    assert_eq!(preimage.as_bytes(), &[0u8; 32]);

    shares[0].zeroize();
    assert_eq!(shares[0].as_bytes(), &[0u8; 32]);

    triple.zeroize();
    assert_eq!((triple.a, triple.b, triple.c), (0, 0, 0));

    // Verificar contrato del trait TripleProvider (next_triple32 y next_batch).
    let mut providers_dyn = OfflineDealerTripleProvider::generate(2, 3, &mut rng).unwrap();
    let p0: &mut dyn TripleProvider = &mut providers_dyn[0];
    let _t1 = p0.next_triple32().unwrap();
    let _t23 = p0.next_batch(2).unwrap();
    assert_eq!(
        p0.next_triple32().unwrap_err(),
        MpcError::InsufficientTriples {
            requested: 1,
            available: 0
        }
    );
}

#[tokio::test]
async fn exact_triple_count_and_bounded_o1_state_pruning() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0008);
    let preimage = Preimage::random(&mut rng);
    let expected = preimage.sha256();
    let n = 3u8;

    let shares = split_xss(&preimage, n, &mut rng).unwrap();
    let report = run_local_mpc_verification(shares.clone(), expected, &mut rng, false)
        .await
        .unwrap();

    assert!(report.verified);
    assert_eq!(report.mesh_metrics.rounds_completed, SHA256_REQUIRED_ROUNDS);
    assert_eq!(
        report.mesh_metrics.active_rounds_now, 0,
        "el transporte debe podar todas las rondas completadas"
    );
    assert!(
        report.mesh_metrics.peak_active_rounds <= 2,
        "el coordinador en memoria solo puede solapar a lo sumo la ronda r y r+1 (O(1)), pico={}",
        report.mesh_metrics.peak_active_rounds
    );

    // Cada nodo envía exactamente 6_128 * 8 bytes (Beaver) + 32 bytes (apertura digest) = 49_056 B.
    let expected_bytes_per_party = (SHA256_REQUIRED_TRIPLES as u64) * 8 + 32;
    assert_eq!(expected_bytes_per_party, 49_056);
    for &sent in &report.mesh_metrics.bytes_per_party {
        assert_eq!(sent, expected_bytes_per_party);
    }
    assert_eq!(
        report.mesh_metrics.total_broadcast_bytes,
        expected_bytes_per_party * u64::from(n)
    );
    assert_eq!(
        report.mesh_metrics.total_p2p_bytes,
        expected_bytes_per_party * u64::from(n) * u64::from(n - 1)
    );

    for (idx, stats) in report.per_party_stats.iter().enumerate() {
        assert_eq!(stats.rounds_executed, SHA256_REQUIRED_ROUNDS);
        assert_eq!(stats.triples_consumed, SHA256_REQUIRED_TRIPLES);
        assert_eq!(stats.triples_zeroized, SHA256_REQUIRED_TRIPLES);
        assert_eq!(stats.masked_values_zeroized, SHA256_REQUIRED_TRIPLES);
        assert_eq!(
            report.per_party_remaining_triples[idx], 0,
            "el proveedor debe consumir exactamente todos los triples precalculados"
        );
        // Estado acotado O(1): 8 registros (32 B) + ventana deslizante de 16 palabras (64 B) = 96 B.
        assert_eq!(stats.working_state_bytes, 96);
        // Lote máximo simultáneo: 8 sumas finales con IV * 2 ANDs = 16 triples.
        assert_eq!(stats.max_live_batch_triples, 16);
        assert_eq!(stats.retained_round_history, 0);
    }

    // Comprobar que faltar 1 solo triple produce MpcError::InsufficientTriples.
    let (transports, _) = InMemoryMeshTransport::new_mesh(n).unwrap();
    let providers =
        OfflineDealerTripleProvider::generate(n, SHA256_REQUIRED_TRIPLES - 1, &mut rng).unwrap();
    let mut handles = Vec::new();
    for ((share, mut transport), mut provider) in shares.into_iter().zip(transports).zip(providers)
    {
        handles.push(tokio::spawn(async move {
            verify_preimage_hash(&share, &expected, &mut transport, &mut provider).await
        }));
    }
    for handle in handles {
        let res = handle.await.unwrap();
        assert!(
            matches!(res, Err(MpcError::InsufficientTriples { .. })),
            "debe fallar con InsufficientTriples si falta 1 triple, obtuvo: {res:?}"
        );
    }
}

#[tokio::test]
async fn ch_maj_gates_and_transport_party_mismatch_errors() {
    let mut rng = ChaCha20Rng::seed_from_u64(0xC4AB_A1AC_0009);
    let n = 3u8;

    let a = rng.next_u32();
    let b = rng.next_u32();
    let c = rng.next_u32();
    let e = rng.next_u32();
    let f = rng.next_u32();
    let g = rng.next_u32();

    let share_u32 = |val: u32, r: &mut ChaCha20Rng| -> Vec<u32> {
        let mut s = vec![0u32; n as usize];
        let mut acc = val;
        for slot in s.iter_mut().take(n as usize - 1) {
            *slot = r.next_u32();
            acc ^= *slot;
        }
        s[n as usize - 1] = acc;
        s
    };

    let sa = share_u32(a, &mut rng);
    let sb = share_u32(b, &mut rng);
    let sc = share_u32(c, &mut rng);
    let se = share_u32(e, &mut rng);
    let sf = share_u32(f, &mut rng);
    let sg = share_u32(g, &mut rng);

    let (transports, observer) = InMemoryMeshTransport::new_mesh(n).unwrap();
    // 1 triple ch + 1 triple maj + 2 triples ch_and_maj = 4 triples por nodo.
    let providers = OfflineDealerTripleProvider::generate(n, 4, &mut rng).unwrap();

    let mut handles = Vec::new();
    for (idx, (mut transport, mut provider)) in transports.into_iter().zip(providers).enumerate() {
        let (ai, bi, ci, ei, fi, gi) = (sa[idx], sb[idx], sc[idx], se[idx], sf[idx], sg[idx]);
        handles.push(tokio::spawn(async move {
            let mut engine = MpcSha256Engine::new(&mut transport, &mut provider);
            let ch1 = engine.ch(ei, fi, gi).await?;
            let maj1 = engine.maj(ai, bi, ci).await?;
            let (ch2, maj2) = engine.ch_and_maj(ei, fi, gi, ai, bi, ci).await?;
            Ok::<(u32, u32, u32, u32, usize), MpcError>((
                ch1,
                maj1,
                ch2,
                maj2,
                provider.remaining(),
            ))
        }));
    }

    let mut ch1_s = Vec::new();
    let mut maj1_s = Vec::new();
    let mut ch2_s = Vec::new();
    let mut maj2_s = Vec::new();
    for handle in handles {
        let (c1, m1, c2, m2, rem) = handle.await.unwrap().unwrap();
        assert_eq!(rem, 0);
        ch1_s.push(c1);
        maj1_s.push(m1);
        ch2_s.push(c2);
        maj2_s.push(m2);
    }

    let expected_ch = (e & f) ^ ((!e) & g);
    let expected_maj = (a & b) ^ (a & c) ^ (b & c);
    assert_eq!(xor_u32_shares(&ch1_s), expected_ch);
    assert_eq!(xor_u32_shares(&ch2_s), expected_ch);
    assert_eq!(xor_u32_shares(&maj1_s), expected_maj);
    assert_eq!(xor_u32_shares(&maj2_s), expected_maj);
    assert_eq!(observer.metrics().rounds_completed, 3);

    // Verificar rechazo si el share y el transporte no coinciden en party_id o total_parties.
    let preimage = Preimage::random(&mut rng);
    let expected_hash = preimage.sha256();
    let shares_3 = split_xss(&preimage, 3, &mut rng).unwrap();
    let shares_2 = split_xss(&preimage, 2, &mut rng).unwrap();

    let (mut transports_3, _) = InMemoryMeshTransport::new_mesh(3).unwrap();
    let mut providers_3 = OfflineDealerTripleProvider::generate(3, 1, &mut rng).unwrap();

    let err_party = verify_preimage_hash(
        &shares_3[1],
        &expected_hash,
        &mut transports_3[0],
        &mut providers_3[0],
    )
    .await
    .unwrap_err();
    assert_eq!(
        err_party,
        MpcError::PartyMismatch {
            share_party: 1,
            transport_party: 0,
        }
    );

    let err_total = verify_preimage_hash(
        &shares_2[0],
        &expected_hash,
        &mut transports_3[0],
        &mut providers_3[0],
    )
    .await
    .unwrap_err();
    assert_eq!(
        err_total,
        MpcError::TotalPartiesMismatch {
            share_parties: 2,
            transport_parties: 3,
        }
    );
}
