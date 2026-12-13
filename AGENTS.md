# AGENTS.md

ZLOCm runs ROCm programs on NVIDIA GPUs using replacement libraries and a `gfx950` / `gfx1250` to PTX translator.
Read [Architecture](docs/ARCHITECTURE.md) before changing structure and [Development](docs/DEVELOPMENT.md) for
commands, prerequisites and environment variables.

## Verify changes

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The full suite includes ABI export checks, Compute Sanitizer and application tests. Set `ZLOCM_IMAGE` to a ROCm
7.2.4 reference with PyTorch 2.11 and provide the other [test prerequisites](docs/DEVELOPMENT.md#tests). Report
any checks that could not run. Tests that require a GPU or an NVIDIA library report missing requirements through
`tests/integration/common/require.rs`.

- For translation changes involving calls, split PTX, state or addressing, start with `cargo test -p zlocm-ptx`
  and `target/release/zlocm check FILE`. Then run the affected GPU tests under `compute-sanitizer --tool memcheck`.
- The trap test deliberately faults the GPU. Run it only with `ZLOCM_FAULT_TESTS=1` on a GPU reserved for the test.
- Put tests under `tests/`. Link unit tests from the module with `#[cfg(test)] #[path = "..."] mod tests;`. Put
  public API tests under `tests/integration/` and use the crate's `[[test]]` targets. [Test inventory](tests/README.md)

## Implement APIs and translation

- Get a HIP signature with `cargo xtask sig hipFoo`. Implement it in `crates/zlocm-hip/src/imp/<area>.rs` and
  register it with `cargo xtask implement hipFoo`. Exports without a public header declaration go in
  `crates/zlocm-hip/src/extra.rs`.
- Follow the generated HIP signature. Use `Option<&T>` or `Option<&mut T>` through `entry::FromC` for required
  pointers that access one value. Raw pointers and handles require `pub unsafe fn`. Use `pub fn` for the other
  entry point implementations.
- Route exported calls through the library's `entry::call` or `entry::unimplemented` so Rust panics stay inside
  the library. Call the CUDA driver through the `zlocm-cuda` table. Pass HIP handles and error codes through when
  they match CUDA. Convert differing values at the call site and document the reason.
- Take architectural properties from the `zlocm-isa` profile and physical properties such as memory, clocks and
  PCI location from the CUDA device. Verify profile values with ROCm's compiler or hardware. Leave unknown
  profile values as `None`.
- Support the `gfx950` and `gfx1250` source ISAs. Adding an architecture needs an explicit request. Preserve
  coverage of every opcode and encoded form with the `every_*_translates` tests. Follow the ISA pseudocode and
  document unresolved interpretations at the code and in [Known gaps](docs/ROADMAP.md#known-gaps).
- Regenerate bindings, ABI lists, forwarders, fixtures and kernel tables with their source generator.
  [Generator index](docs/DEVELOPMENT.md#regenerate)

## Work with ROCm artifacts

- Use `cargo zlocm-run IMAGE COMMAND...` to mount replacements at run time. Keep the ROCm environment intact.
- Check `df -h` before bulk extraction. Process code objects one at a time and keep only the results. Check the size
  of output from long runs. Use the calling UID for mounted output or clean up root-owned files from the container.
  [Artifact handling](docs/DEVELOPMENT.md#working-with-images)

## Style and commits

- Write code and documentation in English. Use rustfmt (`max_width = 120`) and keep Clippy clean.
- Give doc comments one or two sentences that state the contract. Use references where the API allows them and
  keep each `unsafe` block as small as the operation it wraps. Document `# Safety` on public `unsafe fn` except
  entry point implementations.
- Follow ZLUDA's binding, macro and compiler pass patterns where they apply. Keep the upstream notice on imported
  code. [Relation to ZLUDA](docs/ARCHITECTURE.md#relation-to-zluda)
- Commit only when asked.
