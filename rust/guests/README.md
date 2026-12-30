# Per-backend guest sources (moved from steel-restole)

Each `blobgit.rs` is a thin guest entry point that runs `blobgit::BlobGitRead`
through the steel-restole state oracle for its backend:

| backend    | guest entry                          | test (blobgit) |
| ---        | ---                                  | ---            |
| risc0      | `risc0/blobgit.rs` (risc0_zkvm guest) | `risc0/tests.rs` |
| ziren      | `ziren/blobgit.rs` (zkMIPS)          | `ziren/tests.rs` |
| airbender  | `airbender/blobgit.rs` (RISC-V)      | `airbender/tests.rs` |
| sp1        | `sp1/blobgit.rs` (SP1)               | (no blobgit test upstream) |

**Scaffolding status**: these are the sources. The per-backend guest
workspaces (their own toolchain pins, `[patch.crates-io]`, build.rs, and the
`dist/app/blobgit` packaging for airbender) still need to be laid out here —
they were steel-restole's and live next to `steel-risc0-core`,
`steel-ziren-core`, `steel-airbender-core`, `steel-sp1-core`, which this repo
depends on by pinned commit (`steel-restole @ ed11afb`). The guest tests need
`seed_blobgit`/`assert_journal_matches_vector` from this repo's
`rust/vectors` (moved from `steel_conformance::blobgit`).
