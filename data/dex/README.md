# Dex tables

Six JSON files that `crates/vgc-engine-data/build.rs` compiles into the engine: `@pkmn/dex` 0.10.7, as the npm package [`localdex`](https://www.npmjs.com/package/localdex) 0.1.1 has them in `data/`. They are copied unchanged. `SHA256SUMS` holds the checksums CI has pinned since before they were stored here.

`.cargo/config.toml` points `VGC_DEX_DIR` here for builds inside this repository. Set the variable yourself to use other files.

MIT licensed: see `@pkmn/dex` and Pokémon Showdown in [`NOTICE`](../../NOTICE).
