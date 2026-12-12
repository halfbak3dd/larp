# VODKA performance port - status 2026-12-11

Branch `vodka-perf`, based on LarpCity `v1.3.1-amd-rc.2` (`064df78`).
Compile-validated only; no game runs on this branch yet.

## Commits

- `163a411` - Fat LTO + x86-64-v3 (VODKA release profile).
- `3948b64` - RT VBuffer release counters gated with `LARP_RT_COUNTS`
  (six RaytraceVBuffer shaders; 6d7 included).
- `7e1cb8e` - `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` on 48 RayQuery shaders,
  253 sites (matches VODKA's changelog count exactly).
- fence hook commit - the title fence wait with the 25 ms `WaitOnAddress`
  safety net (`LarpCity #5602`), the `FenceWait` table entry, the
  `wait_on_address`/`wake_address` helper, and the `run.rs` install.
  Enabled at startup; `LARP_OPT_FENCE_WAIT=0` disables it.

## Inventory findings

- VODKA is **NVIDIA-only**; do not run its release on AMD.
- Its device-removed / `0x887A0005`/`0x887A0006` fixes belong to a true
  async-compute queue. Our layer's "compute" queue is a second **DIRECT**
  queue (`queues.rs`, `COMPUTE_TYPE = DIRECT`), so those barrier fixes are
  inert for us. Do not port default-on true compute to AMD.
- The 8 ms `LARP_PIPELINE_WAIT_MS` budget is a frame-wait fix, not the TDR
  fix; our 1.3.1 already has it.
- Do not sync `shaders/replace` wholesale: VODKA has 184 names to our 161,
  87 shared names differ, and some differences are our AMD/`precise` fixes.
- Already in 1.3.1: 8 ms budget, warm manifest, alias-pool residency,
  `KEEP_GRAPHICS_PIPELINES`, owned slab, AMD compiler cap (`amdxc64` #208),
  RAY_FLAG in the translator, and the 0.4.7 `amdxc64` descriptor pieces.

## Phase 1 remaining (compile-only)

- `VIEW_SLACK` (typed-buffer view size; #5488/#5522).
- `PERFORM_UPDATE` BLAS geometry/flag validation (#5464).
- Commit-headroom worker throttle (2 GiB / 3 GiB), keeping the AMD cap.
- `LARP_HITCH_MS` long-frame diagnostics.
- Audio MMCSS `"Pro Audio"` + `THREAD_PRIORITY_TIME_CRITICAL`, MXCSR FTZ/DAZ.

## Phase 2 (needs game A/B, frame-time p99)

Fence-wait on/off; in-world pipeline workers; filled levels; `placeline`,
`cullfirst`, `sweepfree`, `cardwait`; `sendprep` last. RX 9060 (RDNA4) first
for compiler-touching items; RX 6600 (RDNA2) for descriptor/heap/RT items.

## Declined

Default-on true compute; wholesale shader sync; translator rewrites; PGO
binary; NVIDIA-only paths (DLSS/Streamline/MFG/Ray Reconstruction/XeSS/NVAPI).
