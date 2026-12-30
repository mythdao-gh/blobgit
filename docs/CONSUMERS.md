# Consumers of blobgit

## prawna's `BlobGate` — the anchor-shape difference

`BlobGate` (`prawna`) reads an anchor source through the **no-arg** interface:

```solidity
interface IBlobAnchorSource {
    function blobAnchor() external view returns (bytes32);
    function blobHashes() external view returns (bytes32[] memory);
    function blobLocations() external view returns (uint256[] memory);
}
```

`BlobGit` exposes the **per-repo** form:

```solidity
function blobAnchorOf(uint256 repoId) external view returns (bytes32);
function blobHashesOf(uint256 repoId) external view returns (bytes32[] memory);
function blobLocationsOf(uint256 repoId) external view returns (uint256[] memory);
```

So `BlobGit` is **not** an `IBlobAnchorSource` (no ABI binding, no import) — a
gate that wants to gate a repo points at a repo-shaped adapter that forwards
`blobAnchor()` → `blobAnchorOf(repoId)`. `@prawna/repost` reads the same
per-repo getters through its `ANCHOR_ABI` seam when given a repo-scoped ABI, and
the repost rule is identical (`repostBlobs(repoId, indices)` on `BlobGit`, same
`blobhash(k) == anchored hash` check as `PrawnaGateway.repostBlobs`).

## steel-restole — the Steel journal

`BlobGitVerifier` consumes a Steel journal. Two checks are injected (the
contract carries no import on steel-restole):

- `ISteelValidator` — the block commitment. **There is no external contract for
  this in steel-restole** (`Steel.sol` exposes `validateCommitment` only as an
  internal library function); steel-restole provides the one-line adapter
  `SteelValidator` next to `Steel.sol`.
- `ISteelReceiptValidator` + `imageId` — the zkVM receipt, which authenticates
  the *journal bytes* (the commitment alone authenticates only the *block*, so a
  caller can attach a fabricated tail to a real commitment). steel-restole's
  `ICallProofReceiptValidator.verifyJournal(bytes32,bytes,bytes)` is
  ABI-identical; the local interface declaration is kept so blobgit stays
  import-free.

## prawna's `prawna-blob` — the payload framing

A repo payload is an ordinary git pack framed with the `PRAWNAB1` envelope
(`encode_blob_payload` / `split_blob_payload`, 31 data bytes per 32-byte field
element, leading zero byte) and split into EIP-4844 blobs with `encode_blobs`.
`blobgit::pack` (`rust/crates/blobgit/src/pack.rs`) is that path:

- `frame_pack(manifest, pack)` → the payload bytes
- `unframe_pack(payload, manifest_len, pack_len)` → `(manifest, pack)`
- `payload_to_blobs(payload)` → `Vec<[u8; BYTES_PER_BLOB]>`

The anchor root is `sha256(payload)`; the blob hashes are the EIP-4844
versioned hashes of the blobs that carry it.
