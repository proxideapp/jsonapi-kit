# Changelog

Each release lists what changed and, first, what breaks.
Versions follow semver: a breaking change bumps the major version, a new feature the minor, and a fix the patch.

## v1.0.0

- JSON:API v1.1 documents.
- A typed model: building, parsing, validation with pointers, relationship resolution.
- A lossless model for tools: any JSON, kept whole, with diagnostics, resolution and edits.
- Query strings: `include`, `fields`, `sort`, `page` and `filter`.
- The Atomic Operations extension.
- Builds on Rust 1.88 and later.
