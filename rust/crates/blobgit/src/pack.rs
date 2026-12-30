//! Repo payload framing: a git packfile packed into the prawna on-blob envelope.
//!
//! The repo payload is an ordinary git pack (`.pack` bytes) framed with the
//! `PRAWNAB1` envelope from `prawna-blob` (31 data bytes per 32-byte field
//! element, a leading zero byte keeping each element canonical), so a single
//! repo payload is `encode_blobs(encode_blob_payload(manifest, pack))` and the
//! anchor root is `sha256(payload)` / the versioned hashes of the blobs.
//!
//! This is the pack <-> blobs path (§3.1 of prawna's PLAN-blob-git): the
//! contract's `anchorRoot` commits to the payload bytes, and `blobHashes` are
//! the EIP-4844 versioned hashes of the blobs carrying them.

/// Frame a git packfile as a blob payload: `manifest || pack` inside the
/// `PRAWNAB1` envelope. `manifest` is the repo manifest bytes (whatever the
/// caller's manifest JSON is — opaque to the envelope).
pub fn frame_pack(manifest: &[u8], pack: &[u8]) -> Vec<u8> {
    prawna_blob::encode_blob_payload(manifest, &[(String::from("pack"), pack.to_vec())])
}

/// Split a framed repo payload back into (manifest, pack bytes).
pub fn unframe_pack(payload: &[u8], manifest_len: usize, pack_len: usize)
    -> Result<(&[u8], &[u8]), prawna_blob::BlobError>
{
    let (manifest_bytes, chunks) = prawna_blob::split_blob_payload(payload, manifest_len, &[pack_len])?;
    Ok((manifest_bytes, chunks[0]))
}

/// Encode a payload into EIP-4844 blobs (31 data bytes per field element).
pub fn payload_to_blobs(payload: &[u8]) -> Vec<[u8; prawna_blob::BYTES_PER_BLOB]> {
    prawna_blob::encode_blobs(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_round_trips_through_the_envelope() {
        let manifest = br#"{"format":"blobgit-pack-1","packBytes":16}"#;
        let pack = b"PACK\x00\x00\x00\x02\x00\x00\x00\x00";
        let payload = frame_pack(manifest, pack);
        let (got_manifest, got_pack) = unframe_pack(&payload, manifest.len(), pack.len()).unwrap();
        assert_eq!(got_manifest, manifest);
        assert_eq!(got_pack, pack);
    }

    #[test]
    fn payload_fits_in_blobs() {
        let manifest = b"m";
        let pack = vec![0xABu8; 4096];
        let payload = frame_pack(manifest, &pack);
        let blobs = payload_to_blobs(&payload);
        assert_eq!(blobs.len(), 1);
        // the anchor root commits to the payload bytes
        assert_ne!(prawna_blob::sha256(&payload), [0u8; 32]);
    }
}
