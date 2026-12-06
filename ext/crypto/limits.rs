// Copyright 2018-2026 the Deno authors. MIT license.

//! What one WebCrypto call may ask for. These calls run on the blocking
//! pool, where nothing can stop them, and allocate outside V8's heap, where
//! an allocation that fails aborts the process. Without the `isolated`
//! feature there are no limits beyond the algorithms' own.

/// The largest RSA modulus `generateKey` makes, in bits.
pub const MAX_RSA_MODULUS_BITS: u32 = if cfg!(feature = "isolated") {
  4096
} else {
  u32::MAX
};

/// The most PBKDF2 iterations `deriveBits` and `deriveKey` run.
pub const MAX_PBKDF2_ITERATIONS: u32 = if cfg!(feature = "isolated") {
  2_000_000
} else {
  u32::MAX
};

/// The most memory one Argon2 derivation uses, in KiB (64 MiB).
pub const MAX_ARGON2_MEMORY_KIB: u32 = if cfg!(feature = "isolated") {
  64 * 1024
} else {
  u32::MAX
};

/// The most Argon2 passes, and lanes.
pub const MAX_ARGON2_PASSES: u32 = if cfg!(feature = "isolated") {
  16
} else {
  u32::MAX
};
pub const MAX_ARGON2_PARALLELISM: u32 = if cfg!(feature = "isolated") {
  16
} else {
  u32::MAX
};

/// The longest bit string `deriveBits` derives, and the longest HMAC or
/// KMAC key `generateKey` makes (1 MiB).
pub const MAX_DERIVED_BITS: u32 = if cfg!(feature = "isolated") {
  8 * 1024 * 1024
} else {
  u32::MAX
};
