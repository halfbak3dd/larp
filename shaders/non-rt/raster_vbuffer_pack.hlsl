// Raster VBuffer pack pass.
//
// Reads the pre-pass hit targets (raster_vbuffer_hit.hlsl) at the VBuffer
// pixel's corresponding full-resolution sample and writes the title's
// 48-byte record with the exact packing confirmed against the 6d7 writer
// and the 2bf consumer (raster_vbuffer_record.hlsl).
//
// Still mapping-dependent (PEACHES):
//   * instance/primitive: the hit's SV_InstanceID / SV_PrimitiveID must be
//     translated to the title's InstanceIndex / PrimitiveIndex (draw offset).
//   * distance: SV_Position.z is clip-space z; the record wants the hit
//     distance. The projection conversion is not applied yet.
//   * elem1 [0:9] / [10:16] and the +128 record index.
//   * entry 17 (normal/flags) is written by the caller, not here.
//
// The packing itself is not a guess: it is the writer's layout.

Texture2D<uint4>  HitIds  : register(t0);
Texture2D<float4> HitBary : register(t1);
RWBuffer<float4>  Records : register(u0);
RWBuffer<float4>  RecordIndex : register(u1);

cbuffer Params : register(b0)
{
    uint VBufferW;
    uint VBufferH;
    uint ScreenW;
    uint ScreenH;
};

struct Hit
{
    uint  instance;
    uint  primitive;
    float bary_x;
    float bary_y;
    float distance;
    uint  flag15;
    uint  flags27;
    uint  field10;
    uint  field7;
    uint  flags28;
    uint  record_index;
};

uint QuantizeBary(float b)
{
    return min((uint)(saturate(b) * 2047.0 + 0.5), 2047u);
}

uint PackElem0(in Hit h)
{
    uint bits = (f32tof16(h.distance) & 0x7FFFu);
    bits |= ((h.flag15 & 1u) << 15);
    bits |= ((QuantizeBary(h.bary_x) & 0x7FFu) << 16);
    bits |= ((h.flags27 & 0x1Fu) << 27);
    return bits;
}

uint PackElem1(in Hit h)
{
    uint bits = (h.field10 & 0x3FFu);
    bits |= ((h.field7 & 0x7Fu) << 10);
    bits |= ((h.instance & 0x7FFFu) << 17);
    return bits;
}

uint PackElem2(in Hit h)
{
    uint bits = (QuantizeBary(h.bary_y) & 0x7FFu);
    bits |= ((h.primitive & 0x1FFFFu) << 11);
    bits |= ((h.flags28 & 0xFu) << 28);
    return bits;
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= VBufferW || id.y >= VBufferH)
    {
        return;
    }
    // One VBuffer record per 4x4 block; the centre sample carries the
    // instance/primitive/barycentrics the title's raster pass kept.
    uint2 hp = uint2(min(id.x * 4u + 2u, ScreenW - 1u),
                     min(id.y * 4u + 2u, ScreenH - 1u));
    uint4 ids = HitIds.Load(int3(hp, 0));
    float4 bary = HitBary.Load(int3(hp, 0));

    Hit h;
    h.instance = ids.x;
    h.primitive = ids.y;
    h.bary_x = bary.x;
    h.bary_y = bary.y;
    // TODO(PEACHES): clip z -> hit distance. Not applied yet.
    h.distance = bary.z;
    h.flag15 = 0;
    h.flags27 = 0;
    // TODO(PEACHES): elem1 [0:9] / [10:16] from the title's record index.
    h.field10 = 0;
    h.field7 = 0;
    h.flags28 = 0;
    h.record_index = 0;

    uint pixel = id.y * VBufferW + id.x;
    uint i = 3u * pixel;
    Records[i + 0] = asfloat(PackElem0(h)).xxxx;
    Records[i + 1] = asfloat(PackElem1(h)).xxxx;
    Records[i + 2] = asfloat(PackElem2(h)).xxxx;
    RecordIndex[pixel] = asfloat(h.record_index).xxxx;
}
