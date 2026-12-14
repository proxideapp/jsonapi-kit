# Contributing

## Building and testing

The Rust version is pinned in `rust-toolchain.toml`, and `rustup` installs it on the first build.

```sh
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
cargo test --doc --all-features
```

CI runs the same four commands, and a pull request needs all of them to pass.
It also runs the linter and the tests with the Cargo features turned off:

```sh
cargo clippy --all-targets --no-default-features -- -D warnings
cargo test --all-targets --no-default-features
```

The only feature is `preserve-order`, which is off by default.
A test that depends on the order of members in `attributes` or `meta` must pass both with and without it.

The crate must keep building on the Rust version that `rust-version` in `Cargo.toml` names.
Raising that version is a breaking change and goes in the changelog.

## Tests

- Tests of the public API are in `tests/`, one file for each area: `tests/document_tests.rs`, `tests/validate_tests.rs`, `tests/query_tests.rs` and so on.
- `tests/integration_tests.rs` uses the crate the way an application does, on the example document of the specification.
- `tests/roundtrip_tests.rs` holds the property tests: a document that is serialized and parsed again is unchanged, and validation never panics.
- `tests/robustness.rs` feeds the crate truncated, mutated, deeply nested and random input, and uses the whole API on whatever parses: nothing may panic.
- Unit tests of private code sit beside it, in a `tests` module at the end of the file.

Name a test after what it covers, such as `empty_to_many` or `dangling_linkage_default`, not as a sentence.

A change to parsing or serialization needs the round-trip tests to keep passing.
A new validation rule needs a test of the pointer it reports, and an entry in `docs/validation.md`.
Where the [JSON:API specification](https://jsonapi.org/format/1.1/) and a test disagree, the specification wins.

## Fuzzing

The fuzz targets in `fuzz/` do what `tests/robustness.rs` does, for far longer and guided by coverage.
There is one for the lossless model, one for the typed model and one for the query parsers.
They need the nightly toolchain and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), and run on Linux and macOS; on Windows, use WSL.

```sh
cargo install cargo-fuzz
cargo test --test robustness seed_fuzz_corpus -- --ignored
cargo +nightly fuzz run lossless -- -max_total_time=300 -dict=fuzz/jsonapi.dict
```

The second command writes the inputs of the robustness tests to `fuzz/corpus`, where the fuzzer starts from them.
The `Fuzz` workflow runs each target for ten minutes every week.

A failure leaves its input in `fuzz/artifacts`.
Fix the cause, and add that input to a test in `tests/` or beside the code, so that it is checked on every change.

## Benchmark

```sh
cargo bench
```

`benches/throughput.rs` times parsing, validating, resolving and writing documents of three sizes.
It has no benchmark framework, so its numbers show a change of tens of percent and not one of two.
Run it before and after a change to the parsers, the validators or the index, and compare how the time grows with the size: each step is linear.

## Documentation

`README.md` is the start page on GitHub and on crates.io.
The guides in `docs/` explain one area each, and `docs/architecture.md` gives the rules the design follows.
The programs in `examples/` are built by `cargo test`, so they keep compiling.
A change to the public API updates the guide for that area and the doc comment of the item, whose example is run by `cargo test --doc`.

## Style

- `cargo fmt` decides the layout.
- Comments say what the reader cannot see in the code, one sentence per line.
- Names are the ones the specification uses: document, resource, resource identifier, relationship, linkage, member, extension, profile.
- A new dependency needs a reason in the pull request, and a permissive licence such as MIT or Apache-2.0.

## Releases

1. Add a `## vX.Y.Z` section to `CHANGELOG.md`, breaking changes first.
2. Set the same version in `Cargo.toml`.
3. Merge to `main`, then tag the merged commit `vX.Y.Z` and push the tag.

The release workflow checks that the tag, the version and the changelog agree, runs CI on the tagged commit, and publishes a GitHub release with that changelog section as its notes.

## Licence

This crate is licensed under MIT or Apache-2.0, at the choice of whoever uses it.

By submitting a contribution, you agree that it is licensed under those same two licences, with no other terms or conditions.
A contribution offered under any other terms is not accepted, and a pull request may not change the licence files or the `license` field in `Cargo.toml`.

You also confirm that the contribution is your own work, or that you have the right to submit it under those licences.
