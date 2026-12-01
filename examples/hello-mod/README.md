# Hello mod template

A minimal, statically linked third-party mod built against the repository's `mods` crate. It draws one line in Street view and reads no game state except the copied `WorldSnapshot::view`.

## Build and test

From the repository root:

```text
cargo test -p hello-mod-template
cargo build -p hello-mod-template
```

These commands need the Rust workspace only. They do not need the original game, a save, extracted assets, `--game-dir`, or any game files. The unit test uses a fake draw context.

## Link into a host build

This template is a Rust library, not a standalone game plug-in. A host that intentionally includes it adds the path dependency and registers it in its `Registry`:

```rust
let mut registry = mods::default_registry();
hello_mod_template::register(&mut registry);
```

Then construct the manager with that registry and a profile enabling the `hello` id. The current game executable registers built-ins only; it does not discover or load third-party crates at runtime. Adding this mod to a game build requires the host/build owner to link the crate and explicitly register it. No original game files are part of the crate or required to compile it.

See [`docs/mods-api.md`](../../docs/mods-api.md) for the API v3 contract, safety boundary, versioning and integration details.
