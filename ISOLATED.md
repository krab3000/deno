# The `isolated-isolate` branch

A fork of deno for embedding deno_core, deno_web, deno_webidl and deno_crypto as a sandbox for
untrusted JavaScript: code that can reach every op it's given must not crash the process, write
to its stdio or reach the system. srd's `crates/srd-isolate` is the embedder, and its tests
(`attacks`, `fuzz`, `functional`) are what checks this branch.

The patches disable or fix; nothing is copied out of deno. What changes behaviour for every
embedder is a fix that could go upstream as is. Everything else is behind a cargo feature that
is off by default, so a build without them is upstream's.

## The patches

One commit each, on top of upstream `2353841` (deno_core 0.413, deno_web 0.291, deno_webidl
0.260, deno_crypto 0.274, v8 158).

| Commit                                    | Where                                    | What and why                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ----------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| core, ops: `catch_panics`                 | `libs/ops/op2`, `libs/core`              | An op's generated entry points are `extern "C"`, so a Rust panic in any op aborted the process. With the feature, the slow, fast and async paths run under `catch_unwind`: a panic terminates that isolate, is recorded, and the event loop returns an `OpPanicked` error. Off, the generated code is upstream's (`deno_ops`' expected outputs pin it).                                                                                                 |
| core: built-in ops return errors          | `libs/core` (always on)                  | Built-in ops that panicked on what JS can pass: a timer of `Infinity` (the deadline saturates), leak tracing's kind, `op_current_user_call_site`'s buffer, `op_compile_function` and `op_eval_context`'s host options, the serializer's host objects and transferred buffers, wasm streaming's abort and close, and `op_print`'s flush. `WebAssembly.compileStreaming` with no handler registered rejects with a `TypeError` instead of aborting. |
| core: `isolated`                          | `libs/core`                              | Drops `op_panic` and the test ops (`op_add*`, `op_void_*`, `op_error_async*`) from the built-in ops. `op_print` writes to the embedder's `PrintSink` in `OpState`, or nowhere: never the process's stdout or stderr.                                                                                                                                                                                                                                  |
| web: blob slice, blob budget, decompression | `ext/web`                              | `op_blob_slice_part`'s `start + len` overflowed (always on: `checked_add`). `BlobStoreTrait::may_store` lets an embedder's store refuse a part (a `RangeError`); the default says yes. `MaxDecompressedBytes` in `OpState` caps what one `DecompressionStream` may write; absent, no cap.                                                                                                                                                              |
| crypto: `isolated`                        | `ext/crypto`                             | Caps on one call: RSA moduli up to 4096 bits, PBKDF2 up to 2M iterations, Argon2 up to 64 MiB, 16 passes and 16 lanes, derived and generated lengths up to 8 Mi bits. Key generation and derivation run on the blocking pool, where terminating the isolate can't stop them. Off, every cap is `u32::MAX`.                                                                                                                                          |
| core, serde_v8, web: fuzz findings        | `libs/core`, `libs/serde_v8`, `ext/web`  | `Vec<T>::from_v8` read an array's elements with `unwrap` (a getter that throws) and allocated its length up front; it reads one at a time now. serde_v8's `deserialize_any` panicked on a `Symbol`. `op_url_get_serialization` panicked with nothing parsed before it. Always on.                                                                                                                                                                       |
| ops: constructors refuse a call without `new` | `libs/ops/op2`                       | An object-wrap (cppgc) constructor called as a plain function wrapped whatever `this` it got (the global object, say), and the garbage collector crashed on it later. The generated slow path throws a `TypeError` unless it's a construct call. Always on.                                                                                                                                                                                             |
| lib: web workers get the embedder's extensions | `cli/lib`                         | `LibWorkerFactoryRoots::worker_extensions` makes extensions for every web worker, as `create_custom_worker` takes them for the main worker, so an embedder's op middleware reaches `worker_threads` and `Worker` too (srd's `crates/srd-vite`). Unset (every caller's `Default`), workers get none, as upstream. Additive.                                                                                                                                                   |
| node: `no_wasi`                           | `ext/node`                               | `node:wasi`'s `WasiContext` works on the host's real disk under its preopens, and its methods are an object-wrap class's, which op middleware doesn't reach. With the feature its constructor throws a `TypeError`, for an embedder that brings its own WASI (srd's `crates/srd-vite`, over its VFS). Off, upstream's. |
| sqlite: no bundled SQLite in the crates     | `Cargo.toml`, `cli`, `cli/rt`            | The workspace's `rusqlite` asked for `bundled`, so deno_kv, deno_cache, deno_webstorage and deno_node_sqlite compiled their own SQLite into any program that links deno_runtime. A program with an SQLite of its own (srd links DoltLite through `libsqlite3-sys`) then couldn't build: Cargo allows one `links = "sqlite3"` crate. The crates now link whatever SQLite the program links; the `deno` and `denort` binaries ask for `bundled` themselves, so they build as before. An embedder brings one with the features the workspace's `rusqlite` names (`unlock_notify`, `session`: SQLite built with `SQLITE_ENABLE_UNLOCK_NOTIFY`, `_PREUPDATE_HOOK` and `_SESSION`). |
| runtime: `common_extensions` is public    | `runtime/worker.rs`                      | The list of the runtime snapshot's extensions, in its order, was private to the worker. V8 gives every isolate of a process one read-only heap, so an embedder whose other isolates run beside a `MainWorker` starts them from deno's snapshot too, and needs that list to (srd's `crates/srd-base`). Additive. |
| node: module hooks fall through as Node's do | `ext/node/polyfills/01_require.js` | With a `module.registerHooks` load hook registered, the end of the chain answered every file with its text. A CJS `require` then compiled a `.node` addon's bytes and a `.json` file as CommonJS, and an ESM import of a CJS file (or TypeScript) was evaluated from that raw text as ESM. Now the default load answers `format: "addon"` with no source for `.node` and `format: "json"` for `.json`, as Node's does, and an ESM chain that returns the default result untouched falls through to the Rust default load (CJS translation, TypeScript). Found running srd, whose code loader registers hooks. |
| node: `parentPort.removeAllListeners`     | `ext/node/polyfills/worker_threads.ts` | It threw `ERR_NOT_IMPLEMENTED`. It now removes every listener of one event, or of all, through `off`, from the maps `on` and `once` keep. vitest's thread pool calls it at each worker's teardown. |
| node: `fs.exists` of an empty path is `false` | `ext/node/ops/fs.rs` | `existsSync("")` threw the permission check's "Empty path is not allowed" whenever permissions weren't all granted, where Node answers `false`. Vite's dev server asks it of `publicDir: false` (srd's views isolate, `crates/srd-host`). |

## What isn't here

- The V8 sandbox (`v8_enable_sandbox`) needs rusty_v8 built from source; its prebuilt libraries
  don't have it. That's a fork of rusty_v8, later.
- Removing ops an embedder doesn't want needs no patch: extension middleware (`OpDecl::disable`)
  reaches deno_core's own ops too. srd-isolate keeps an allowlist that way. A disabled op's
  slow path throws; its fast path does nothing.
- Object-wrap classes' methods aren't ops and middleware doesn't reach them; srd-isolate fuzzes
  them.

## Rebasing onto a new upstream

```sh
git fetch upstream
git rebase upstream/main isolated-isolate   # one small commit at a time; conflicts are local
cargo test --manifest-path libs/ops/Cargo.toml        # the generated code, with the feature off
UPDATE_EXPECTED=1 cargo test --manifest-path libs/ops/Cargo.toml   # only if an .out changed on purpose
```

Then, in srd's `crates/`, with `[patch.crates-io]` pointing at the rebased branch (and the
versions in `srd-isolate/Cargo.toml` moved to what upstream publishes):

```sh
cargo test -p srd-isolate --test attacks
cargo test -p srd-isolate --test fuzz          # every allowed op and object class
cargo test -p srd-isolate --test functional    # includes ALLOWED_OPS against the registered ops
```

A new op in an allowed extension is disabled until it's added to `ALLOWED_OPS`; a new object
class fails `functional` until it's in `OBJECT_CLASSES`, so the fuzz picks it up.

This repository's `.cargo/config.toml` asks for lld; build these crates from outside it (through
`--manifest-path`, or from srd's workspace) if lld isn't installed.
