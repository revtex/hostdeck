# PuTTY test keys

Throwaway keys made by PuTTYgen, copied from the tests of the `ssh-key` crate (RustCrypto, Apache-2.0 OR MIT) for the key reading and conversion tests in `src/key_files.rs`. The `_enc` files have the passphrase `123`. Never use them for anything else.

- `id_ed25519.ppk`, `id_ed25519_enc.ppk`, `id_ecdsa_p256_enc.ppk`: format version 3 (PuTTY 0.75 and later; Argon2).
- `id_rsa_3072_v2.ppk`, `id_rsa_3072_v2_enc.ppk`: format version 2 (older PuTTY; `.ppk2` in `ssh-key`).
