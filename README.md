# @mythdao/blobgit — Git hosting over EIP-4844 blob anchors

A git repo is a packfile carried in blobs behind a blob anchor, its refs are
on-chain state, and a push is authorised by **a blob check plus a signature
check** — the two things the chain can verify.

## What is in here

```
contracts/src/BlobGit.sol          the registry: repos, refs, blob-anchor surface, push auth
contracts/src/BlobGitVerifier.sol  the Steel journal verifier (dependency questions for consumers)
contracts/test/                    forge tests (42: 17 + 25)
rust/crates/blobgit/               the guest app crate: BlobGitRead, journal, request (+ pack framing)
rust/vectors/                      the pinned BlobGit bytecode + shared read vector
rust/backends/<vm>/methods/        per-backend guest binary + end-to-end test (risc0, ziren, sp1, airbender)
```

## The contract

`BlobGit` is one registry per chain (permissionless repo creation):

- `repoId = uint256(keccak256(abi.encode(owner, name)))`
- refs: `mapping(repoId => mapping(refName => commit))` — a `git fetch` reads them
  with one `eth_call`, or one Steel proof for a trustless read
- push: the tx must carry the pack's blobs (`blobhash(i)` is the versioned hash
  of the pushed objects) **and** an EIP-712 signature over
  `(repoId, refsHash, anchorRoot, nonce)` from the repo owner or an authorised
  signer
- repost: permissionless, same rule as `PrawnaGateway.repostBlobs` — the tx's
  `blobhash(k)` must equal the anchored blob, so the anchor is commitment-stable

The blob-anchor surface is the per-repo form: `blobAnchorOf(repoId)`,
`blobHashesOf(repoId)`, `blobLocationsOf(repoId)`. (Prawna's `BlobGate` reads
the no-arg `blobAnchor()/blobHashes()/blobLocations()` form, so a caller that
wants to gate a repo points the gate at a repo-shaped adapter; this is a naming
convention, not an ABI binding — see `docs/CONSUMERS.md`.)

## The verifier

`BlobGitVerifier` answers "does this Steel journal prove that ref X of repo R is
commit C" for a consumer that depends on a repo (e.g. an agent syncing files).
Two checks are injected, because a journal arrives as calldata:

1. **receipt** (`ISteelReceiptValidator` + `imageId`) — authenticates the journal
   bytes, tail included (`validateCommitment` only authenticates the *block*);
2. **commitment** (`ISteelValidator`) — the journal's block is a real recent
   block on this chain.

## Dependencies

- **steel-restole** (pinned): the Steel commitment layer and — via the Rust half —
  `steel-core` + the per-backend core crates.
- **prawna** (pinned): `prawna-blob`, the on-blob payload framing
  (`PRAWNAB1` envelope, 31-bytes-per-field-element packing, manifest root,
  versioned hash, availability horizon) that a repo payload is packed into.

## Journal layout (finalised with steel-restole)

```
offset 0..96   Steel.Commitment abi_encode(): (uint256 id, bytes32 digest, bytes32 configID)
offset 96..    abi_encode_params(uint256 repoId, bytes32 anchorRoot,
                                 bytes32[] refNames, bytes32[] commits, bytes32[] blobHashes)
```

The tail is a **flat** `abi_encode_params`, not one tuple (a tuple adds a
leading offset word, so the commitment would not be the first 96 bytes).
`abi.decode` ignores trailing data, so `BlobGitJournal.decode` re-encodes and
requires `tail.length` to match — a grown tail is a deliberate joint edit.

## Tests

```sh
forge test                                   # 42 (BlobGit 17, BlobGitVerifier 25)
cargo test --manifest-path rust/Cargo.toml   # blobgit crate + vector unit tests
```

Per-backend guest tests (each backend is its own workspace; they need their toolchain):

```sh
cargo test --manifest-path rust/backends/risc0/methods/Cargo.toml                     # 2 (Prague + Base Mainnet)
RUSTUP_TOOLCHAIN=nightly-2026-09-17 cargo test --release --manifest-path rust/backends/ziren/methods/Cargo.toml
RUSTUP_TOOLCHAIN=nightly-2026-08-18 cargo test --manifest-path rust/backends/airbender/methods/Cargo.toml
cargo test --manifest-path rust/backends/sp1/methods/Cargo.toml                       # prefetched-oracle replay
```
