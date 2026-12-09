// Raster VBuffer pre-pass pixel shader.
//
// Runs as a variant of the title's opaque visibility pass (VS
// `1df91ec81a678fd0`, PS `2d0cace65bc05bb2`), at the VBuffer resolution
// (480x272 = 1920x1088 / 4). The title's VS and its bound vertex/index/
// instance buffers are unchanged; only the pixel shader and the render
// targets change. This shader captures the raw fields; the pack pass maps
// them to the exact 48-byte record (raster_vbuffer_record.hlsl) once the
// instance/primitive mapping is confirmed against the draw log.
//
// Inputs match the VS output exactly:
//   SV_Position, TEXCOORD0 uint (the title's instance data),
//   TEXCOORD6 float.
//
// Outputs (three layer-owned targets, no title binding added):
//   SV_Target0  R32G32B32A32_UINT   instance id, primitive id,
//                                   TEXCOORD0, TEXCOORD6 bits
//   SV_Target1  R32G32B32A32_FLOAT  bary.x, bary.y, SV_Position.z, 1
//
// Depth test/writes are the title's opaque state against a layer-owned
// 480x272 depth, so the pre-pass keeps exactly the nearest fragment.

struct VSOut
{
    float4 Position : SV_Position;
    nointerpolation uint Data0 : TEXCOORD0;
    float Data6 : TEXCOORD6;
};

struct PSOut
{
    uint4 Ids : SV_Target0;
    float4 Bary : SV_Target1;
};

PSOut main(VSOut input, uint primitive : SV_PrimitiveID,
           float3 bary3 : SV_Barycentrics)
{
    PSOut o;
    // The title's VS does not output SV_InstanceID; its TEXCOORD0 carries the
    // instance data. The pack pass maps it to the consumer's instance index.
    o.Ids = uint4(input.Data0, primitive, 0, asuint(input.Data6));
    o.Bary = float4(bary3.x, bary3.y, input.Position.z, 1.0f);
    return o;
}
