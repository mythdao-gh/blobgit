//! SP1 blob-git read, via the **prefetched** oracle protocol.
//!
//! SP1's guest input is a pre-filled buffer (no guest→host callback), so the host runs the app
//! once natively to record the oracle's responses (the *preflight*) and then hands them to the
//! guest in order. This test exercises that flow without needing SP1's proving toolchain:
//!
//! 1. run the app natively against a **recording** transport (RPC-backed) to collect the ordered
//!    encoded responses;
//! 2. replay the app against a **prefetched** transport (the same one the guest uses) holding
//!    exactly those responses, and check the journal matches the shared vector.
//!
//! The prefetched transport is what `steel-sp1-core`'s guest glue feeds `EthOracleEnv`; the
//! recording transport is the same `RecordingTransport` the host uses to build `SP1Stdin`.

use alloy::providers::ProviderBuilder;
use blobgit::{BlobGitRead, BlobGitReadRequest};
use blobgit_vectors::{BlobGitVector, assert_journal_matches_vector, seed_blobgit};
use steel_core::ethereum::STEEL_TEST_PRAGUE_CHAIN_SPEC;
use steel_core::oracle::{CborCodec, EthOracleEnv, OracleBlockId};

const PORT: u16 = 18559;

fn request_for(vector: &BlobGitVector) -> BlobGitReadRequest {
    BlobGitReadRequest {
        chain_id: vector.chain_spec().chain_id(),
        contract: vector.contract,
        repo_id: vector.repo_id.to_be_bytes::<32>(),
        ref_names: vector.ref_names.iter().map(|n| n.0).collect(),
    }
}

/// Replay `responses` through the guest transport and return the journal.
fn replay(responses: Vec<Vec<u8>>, request: &BlobGitReadRequest) -> Vec<u8> {
    let chain_spec = request.chain_spec().expect("known chain id").clone();
    let transport = steel_sp1_core::Sp1PrefetchedTransport::new(responses);
    let mut env: EthOracleEnv<_, CborCodec> =
        EthOracleEnv::init(chain_spec, OracleBlockId::Latest, transport).expect("oracle init");
    let repo_id = alloy_primitives::U256::from_be_bytes(request.repo_id);
    let recorded = BlobGitRead::read(&mut env, request.contract, repo_id, &request.ref_names)
        .expect("recording");
    let mut validated_env = env.finalize().expect("finalize");
    let validated = BlobGitRead::read(
        &mut validated_env,
        request.contract,
        repo_id,
        &request.ref_names,
    )
    .expect("validation");
    assert_eq!(recorded, validated, "recording and validation must agree");
    validated.journal(validated_env.commitment())
}

#[tokio::test(flavor = "multi_thread")]
async fn sp1_preflight_records_and_replay_matches_the_vector() {
    let chain_spec = STEEL_TEST_PRAGUE_CHAIN_SPEC.clone();
    let fork = chain_spec.forks.keys().next_back().unwrap();
    let provider = ProviderBuilder::new()
        .connect_anvil_with_wallet_and_config(|anvil| {
            anvil.chain_id(chain_spec.chain_id()).port(PORT).args([
                "--hardfork",
                fork.to_string().as_str(),
                "--network",
                "ethereum",
            ])
        })
        .unwrap();
    let signer = alloy::providers::WalletProvider::default_signer_address(&provider);
    let vector = seed_blobgit(provider.clone(), signer, chain_spec.chain_id())
        .await
        .expect("seed BlobGit vector");
    let request = request_for(&vector);

    // 1. preflight: run the app natively against a recording transport (RPC-backed)
    let rpc_url = format!("http://localhost:{PORT}");
    let chain_for_preflight = chain_spec.clone();
    let req_for_preflight = request.clone();
    let responses = std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::channel();
        scope.spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let out = rt.block_on(async move {
                let oracle_provider = ProviderBuilder::new().connect_http(rpc_url.parse().unwrap());
                let (recorder, shared) = steel_sp1_host::RecordingTransport::shared(
                    oracle_provider,
                    chain_for_preflight.clone(),
                );
                let mut env: EthOracleEnv<_, CborCodec> =
                    EthOracleEnv::init(chain_for_preflight, OracleBlockId::Latest, recorder)
                        .expect("preflight init");
                let repo_id = alloy_primitives::U256::from_be_bytes(req_for_preflight.repo_id);
                let recorded = BlobGitRead::read(
                    &mut env,
                    req_for_preflight.contract,
                    repo_id,
                    &req_for_preflight.ref_names,
                )
                .expect("preflight recording");
                let mut validated = env.finalize().expect("preflight finalize");
                let validated = BlobGitRead::read(
                    &mut validated,
                    req_for_preflight.contract,
                    repo_id,
                    &req_for_preflight.ref_names,
                )
                .expect("preflight validation");
                assert_eq!(recorded, validated);
                shared.take()
            });
            tx.send(out).unwrap();
        });
        rx.recv().unwrap()
    });

    // 2. replay the recorded responses through the prefetched transport (the guest transport)
    let journal = replay(responses, &request);

    // 3. the journal must match the seeded vector
    assert_journal_matches_vector(&journal, &vector).expect("journal must match the vector");
}
