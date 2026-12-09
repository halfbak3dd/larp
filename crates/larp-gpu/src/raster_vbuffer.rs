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
use std::sync::atomic::{AtomicBool, Ordering};

/// The pre-pass clears its targets at the next draw after a frame boundary.
static NEEDS_CLEAR: AtomicBool = AtomicBool::new(true);

/// A frame boundary (a present): the pre-pass clears its targets at the
/// next draw.
pub(crate) fn frame() {
    NEEDS_CLEAR.store(true, Ordering::Relaxed);
}

/// Whether the pre-pass must clear before drawing.
pub(crate) fn take_clear() -> bool {
    NEEDS_CLEAR.swap(false, Ordering::Relaxed)
}

/// The layer's hit targets: one record's raw fields per VBuffer pixel.
#[cfg(feature = "raster-vbuffer")]
pub(crate) struct Targets {
    pub(crate) ids: ID3D12Resource,
    pub(crate) bary: ID3D12Resource,
    pub(crate) depth: ID3D12Resource,
}

#[cfg(feature = "raster-vbuffer")]
static TARGETS: std::sync::OnceLock<Option<Targets>> = std::sync::OnceLock::new();

/// The hit targets, made at the first pre-pass (the device exists then).
#[cfg(feature = "raster-vbuffer")]
pub(crate) fn targets() -> Option<&'static Targets> {
    TARGETS
        .get_or_init(|| {
            let host = crate::host::host()?;
            make(&host.device)
        })
        .as_ref()
}

#[cfg(feature = "raster-vbuffer")]
fn make(device: &ID3D12Device) -> Option<Targets> {
    Some(Targets {
        ids: texture(
            device,
            480,
            272,
            DXGI_FORMAT_R32G32B32A32_UINT,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        )?,
        bary: texture(
            device,
            480,
            272,
            DXGI_FORMAT_R32G32B32A32_FLOAT,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        )?,
        depth: texture(
            device,
            480,
            272,
            DXGI_FORMAT_D32_FLOAT,
            D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
            D3D12_RESOURCE_STATE_DEPTH_WRITE,
        )?,
    })
}

#[cfg(feature = "raster-vbuffer")]
fn texture(
    device: &ID3D12Device,
    width: u64,
    height: u32,
    format: DXGI_FORMAT,
    flags: D3D12_RESOURCE_FLAGS,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES::default();
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Alignment: 0,
        Width: width,
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: flags,
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a live device; the description and heap are plain.
    unsafe {
        device
            .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made)
            .ok()?;
    }
    made
}

#[cfg(feature = "raster-vbuffer")]
use windows::Win32::Graphics::Direct3D12::{
    D3D12_BLEND_ONE, D3D12_BLEND_OP_ADD, D3D12_BLEND_ZERO, D3D12_GRAPHICS_PIPELINE_STATE_DESC,
    D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_LOGIC_OP_NOOP, D3D12_RENDER_TARGET_BLEND_DESC,
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
    D3D12_RESOURCE_FLAGS, D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_RESOURCE_STATE_RENDER_TARGET,
    D3D12_RESOURCE_STATES, D3D12_SHADER_BYTECODE, D3D12_TEXTURE_LAYOUT_UNKNOWN, ID3D12Device,
    ID3D12PipelineState, ID3D12Resource,
};
#[cfg(feature = "raster-vbuffer")]
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT,
    DXGI_FORMAT_R32G32B32A32_UINT, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};

/// The hit pre-pass description: the title's opaque state with the hit pixel
/// shader and the two layer targets. The targets are UINT/float and the depth
/// is D32, so blending is off and the stencil is disabled; either one makes
/// `CreateGraphicsPipelineState` refuse the description.
#[cfg(feature = "raster-vbuffer")]
pub(crate) fn hit_desc(
    desc: &D3D12_GRAPHICS_PIPELINE_STATE_DESC,
    ps: &[u8],
) -> D3D12_GRAPHICS_PIPELINE_STATE_DESC {
    // SAFETY: a plain description; the copy borrows the pointers it came with
    // (the root signature, the VS/input layout), which outlive the call. The
    // windows description holds the root signature in `ManuallyDrop`, so
    // dropping the copy releases nothing.
    let mut d = unsafe { std::ptr::read(desc) };
    d.PS = D3D12_SHADER_BYTECODE {
        pShaderBytecode: ps.as_ptr().cast(),
        BytecodeLength: ps.len(),
    };
    d.RTVFormats = [
        DXGI_FORMAT_R32G32B32A32_UINT,
        DXGI_FORMAT_R32G32B32A32_FLOAT,
        DXGI_FORMAT_UNKNOWN,
        DXGI_FORMAT_UNKNOWN,
        DXGI_FORMAT_UNKNOWN,
        DXGI_FORMAT_UNKNOWN,
        DXGI_FORMAT_UNKNOWN,
        DXGI_FORMAT_UNKNOWN,
    ];
    d.NumRenderTargets = 2;
    d.DSVFormat = DXGI_FORMAT_D32_FLOAT;
    d.SampleDesc = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };
    d.SampleMask = u32::MAX;
    d.BlendState.RenderTarget[0] = no_blend();
    d.BlendState.RenderTarget[1] = no_blend();
    d.DepthStencilState.StencilEnable = false.into();
    d
}

/// A render-target blend state that writes the fragment as it is. Blending is
/// illegal on the hit targets' `R32G32B32A32_UINT` first target.
#[cfg(feature = "raster-vbuffer")]
fn no_blend() -> D3D12_RENDER_TARGET_BLEND_DESC {
    D3D12_RENDER_TARGET_BLEND_DESC {
        BlendEnable: false.into(),
        LogicOpEnable: false.into(),
        SrcBlend: D3D12_BLEND_ONE,
        DestBlend: D3D12_BLEND_ZERO,
        BlendOp: D3D12_BLEND_OP_ADD,
        SrcBlendAlpha: D3D12_BLEND_ONE,
        DestBlendAlpha: D3D12_BLEND_ZERO,
        BlendOpAlpha: D3D12_BLEND_OP_ADD,
        LogicOp: D3D12_LOGIC_OP_NOOP,
        RenderTargetWriteMask: 0xF,
    }
}

/// The raster VBuffer pre-pass pipeline, or `None` (logged) when the hit
/// shader or the host refuses it. `desc` is the title's opaque pipeline
/// description.
#[cfg(feature = "raster-vbuffer")]
pub(crate) fn hit_pipeline(
    device: &ID3D12Device,
    desc: &D3D12_GRAPHICS_PIPELINE_STATE_DESC,
) -> Option<ID3D12PipelineState> {
    let Some(bytes) = crate::shader_replace::named("raster_vbuffer_hit.pixel.dxil") else {
        tracing::warn!(
            "raster VBuffer hit: the hit shader is not in the replacement folder; the pre-pass is off"
        );
        return None;
    };
    let d = hit_desc(desc, &bytes);
    // SAFETY: live bytecode for the call; the host copies it.
    let pso = match unsafe { device.CreateGraphicsPipelineState(&d) } {
        Ok(pso) => pso,
        Err(error) => {
            tracing::warn!(
                %error,
                "raster VBuffer hit: the host refused the pipeline; the pre-pass is off"
            );
            return None;
        }
    };
    crate::host::name(&pso, || "raster VBuffer hit".into());
    Some(pso)
}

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

#[cfg(all(test, feature = "raster-vbuffer"))]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_D24_UNORM_S8_UINT, DXGI_FORMAT_R8G8B8A8_UNORM,
    };

    #[test]
    fn the_hit_description_sets_the_hit_targets_and_disables_blending_and_stencil() {
        let mut title = D3D12_GRAPHICS_PIPELINE_STATE_DESC::default();
        title.NumRenderTargets = 8;
        title.RTVFormats = [DXGI_FORMAT_R8G8B8A8_UNORM; 8];
        title.DSVFormat = DXGI_FORMAT_D24_UNORM_S8_UINT;
        title.SampleDesc = DXGI_SAMPLE_DESC { Count: 4, Quality: 2 };
        title.BlendState.RenderTarget[0].BlendEnable = true.into();
        title.DepthStencilState.StencilEnable = true.into();

        let ps = [0x44u8, 0x58, 0x49, 0x4c];
        let hit = hit_desc(&title, &ps);

        assert_eq!(hit.NumRenderTargets, 2);
        assert_eq!(hit.RTVFormats[0], DXGI_FORMAT_R32G32B32A32_UINT);
        assert_eq!(hit.RTVFormats[1], DXGI_FORMAT_R32G32B32A32_FLOAT);
        assert_eq!(hit.RTVFormats[2], DXGI_FORMAT_UNKNOWN);
        assert_eq!(hit.DSVFormat, DXGI_FORMAT_D32_FLOAT);
        assert_eq!(hit.SampleDesc.Count, 1);
        assert_eq!(hit.SampleDesc.Quality, 0);
        assert_eq!(hit.SampleMask, u32::MAX);
        assert!(!hit.BlendState.RenderTarget[0].BlendEnable.as_bool());
        assert!(!hit.BlendState.RenderTarget[1].BlendEnable.as_bool());
        assert!(!hit.DepthStencilState.StencilEnable.as_bool());
        assert_eq!(hit.PS.BytecodeLength, ps.len());
        assert_eq!(hit.PS.pShaderBytecode, ps.as_ptr().cast::<std::ffi::c_void>());
        // The description is copied: the title's own is untouched.
        assert_eq!(title.NumRenderTargets, 8);
    }
}