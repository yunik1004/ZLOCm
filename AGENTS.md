# AGENTS.md

ZLOCm runs ROCm programs on NVIDIA GPUs and translates `gfx950` and `gfx1250` kernels to PTX. Read the architecture
guide before changing code structure. Use the development guide for commands and prerequisites.
[Architecture](docs/ARCHITECTURE.md) · [Development](docs/DEVELOPMENT.md)

## Verify changes

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Set `ZLOCM_IMAGE` to a ROCm 7.2.4 reference with PyTorch 2.11 for the full suite, which includes ABI checks, Compute
Sanitizer and application tests. Report any checks you could not run. Tests use `tests/integration/common/require.rs`
to report missing GPU and library dependencies. [Test prerequisites](docs/DEVELOPMENT.md#tests)

- Run CPU checks with `python3 tests/run.py run cpu`. Use `python3 tests/run.py run app --case NAME` for one
  application test. To rerun failed and unfinished jobs, pass the saved report to `retry`. [Test commands](docs/DEVELOPMENT.md#tests)
- Check HIP link changes with raw SPIR-V and with plain and compressed bundles. Run the retry test against
  the COMGR release that exhibited the failure. [HIP link tests](docs/DEVELOPMENT.md#hip-link-tests)
- For translation changes involving calls, split PTX, state or addressing, start with `cargo test -p zlocm-ptx`
  and `target/release/zlocm check FILE`. Then run the affected GPU tests under `compute-sanitizer --tool memcheck`.
- The trap test deliberately faults the GPU. Run it only with `ZLOCM_FAULT_TESTS=1` on a GPU reserved for the test.
- To verify direct GPU file I/O, disable compatibility mode for hipFile or HSA AIS and in cuFile.
  Check the transfer and the storage backend counters. A file round trip in compatibility mode exercises
  the POSIX path. [GPU file I/O requirements](docs/DEVELOPMENT.md#use-direct-gpu-file-io)
- Put tests under `tests/`. Link unit tests from the module with `#[cfg(test)] #[path = "..."] mod tests;`. Put
  public API tests under `tests/integration/` and use the crate's `[[test]]` targets. [Test inventory](tests/README.md)

## Implement APIs and translation

- Get a HIP signature with `cargo xtask sig hipFoo`. Implement it in `crates/zlocm-hip/src/imp/<area>.rs` and
  register it with `cargo xtask implement hipFoo`. Exports without a public header declaration go in
  `crates/zlocm-hip/src/extra.rs`.
- Follow the generated HIP signature. For a required pointer to one value, accept `Option<&T>` or `Option<&mut T>`
  through `entry::FromC`. Declare functions that take raw pointers or handles as `pub unsafe fn`. Use `pub fn`
  for the remaining entry points.
- Route exported calls through the library's `entry::call` or `entry::unimplemented` so Rust panics stay inside
  the library. Call the CUDA driver through the `zlocm-cuda` table. Pass HIP handles and error codes through when
  they match CUDA. Convert differing values at the call site and document the reason.
- Take architectural properties from the `zlocm-isa` profile and physical properties such as memory, clocks and
  PCI location from the CUDA device. Verify profile values with ROCm's compiler or hardware. Leave unknown
  profile values as `None`.
- Support the `gfx950` and `gfx1250` source ISAs. Add another architecture on explicit request. Preserve the opcode
  and encoded-form coverage checked by `every_*_translates`. Follow the ISA pseudocode. Record unresolved cases
  beside the implementation and in the roadmap. [Instruction interpretations](docs/ROADMAP.md#instruction-interpretations)
- Regenerate bindings, ABI lists, forwarders, fixtures and kernel tables with their source generator.
  [Generator index](docs/DEVELOPMENT.md#regenerate)
- Add newer ROCm symbols through the supplemental manifests in `crates/zlocm-libs/src`. Register each
  manifest by SONAME in the library registry. Check the signatures against the target SDK and verify
  linked symbol versions and data exports. [Library registry](crates/zlocm-libs/src/lib.rs)
- Exercise profiling through the consumer that reads the trace. Build the standalone ROCProfiler bridge
  against the SDK that loads it. [Profiling commands](docs/DEVELOPMENT.md#profile-gpu-activity-with-rocprofv3)
- Use the fabric fixture to check GPU reads, writes and mapping lifetime across processes. The IMEX case needs
  access to the same CUDA IMEX channel in both processes. [HSA fabric test](docs/DEVELOPMENT.md#the-hsa-runtime)
- Check clustered kernels with `zlocm check` and run the cluster fixtures under Compute Sanitizer. Include the
  cooperative path when changing cluster barriers, LDS, or graph capture. For HSA dispatch changes, also run the
  extended AQL packet fixture. [Cluster fixtures](docs/DEVELOPMENT.md#cluster-tests)

## Work with ROCm artifacts

- Use `cargo zlocm-run IMAGE COMMAND...` to mount replacements at run time. Keep the ROCm environment intact.
- Check `df -h` before bulk extraction. Process code objects one at a time and keep only the results. Check the size
  of output from long runs. Use the calling UID for mounted output or clean up root-owned files from the container.
  [Artifact handling](docs/DEVELOPMENT.md#working-with-images)

## Style and commits

- Write code and documentation in English. Use rustfmt (`max_width = 120`) and keep Clippy clean.
- State the contract in one or two sentences in doc comments. Use references where the API allows them. Limit each
  `unsafe` block to the operation that needs it. Document `# Safety` on public `unsafe fn` except entry point
  implementations.
- Follow ZLUDA's binding, macro and compiler pass patterns where they apply. Keep the upstream notice on imported
  code. [Relation to ZLUDA](docs/ARCHITECTURE.md#relation-to-zluda)
- Commit only when asked.
