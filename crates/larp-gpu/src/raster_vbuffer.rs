//! The raster VBuffer producer's first code: a draw/instance recorder.
//!
//! The pass contract (`docs/non-rt-raster-vbuffer-contract.md`) lists
//! "instance/primitive availability per draw" as an open item. This module
//! records the first draw of each host pipeline: topology, counts, first
//! instance, render targets and depth. It is compiled only with the
//! `raster-vbuffer` feature, so the public build is unchanged. The pass
//! itself is not drawn here.
//!
//! Log: `LARP_LOG=larp_gpu::raster_vbuffer=info`.

use std::collections::HashSet;
use std::sync::Mutex;

static SEEN: Mutex<Option<HashSet<usize>>> = Mutex::new(None);

/// One title draw's producer-side shape, once per host pipeline.
#[allow(clippy::too_many_arguments)]
pub(crate) fn note_draw(
    pipeline: usize,
    name: &str,
    topology: u32,
    indexed: bool,
    count: u32,
    instances: u32,
    first: u32,
    base: i32,
    first_instance: u32,
    targets: &[usize],
    depth: usize,
) {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashSet::new);
    if !seen.insert(pipeline) {
        return;
    }
    tracing::info!(
        target: "larp_gpu::raster_vbuffer",
        pipeline,
        name,
        topology,
        indexed,
        count,
        instances,
        first,
        base,
        first_instance,
        targets = ?targets,
        depth,
        "raster VBuffer: first draw for pipeline"
    );
}
