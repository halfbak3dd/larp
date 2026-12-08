// Raster VBuffer record packing core.
//
// Confirmed against both sides:
//   writer  `shaders/replace/6d7fe7745ab9c6d8.compute.hlsl`, `h_rwbuf_171_512`
//           (three float4 at 3 * pixel, each `.xxxx`), and
//   consumer `2bf91065944bcff4.compute`, which reads 3 * pixel, +1, +2 and
//           takes `.x` of each.
//
// Consumer decode (handoff MESSAGE 652e2e3):
//   elem0.x  [0:14]  distance, 15-bit half-float low bits (legacyF16ToF32)
//            [15]    flag
//            [16:26] bary.x, 11-bit (2047 *)
//            [27:31] flags
//   elem1.x  [0:9]   10-bit field
//            [10:16] 7-bit field
//            [17:31] instance index (consumer: instance * 64 + 52 into +128)
//   elem2.x  [0:10]  bary.y, 11-bit (2047 *)
//            [11:27] primitive, 17-bit
//            [28:31] flags
//
// The 10-bit / 7-bit fields and the +128 record are still being named by
// PEACHES; they are passed in, not invented here.
//
// The producer (raster re-draw or visibility decode) fills `Hit`; this file
// owns the exact bit packing and the 48-byte store so both paths agree.

struct Hit
{
    uint  instance;       // elem1 [17:31]
    uint  primitive;      // elem2 [11:27]
    float bary_x;         // elem0 [16:26], quantised to 0..2047
    float bary_y;         // elem2 [0:10],  quantised to 0..2047
    float distance;       // elem0 [0:14], 15-bit half-float low bits
    uint  flag15;         // elem0 [15]
    uint  flags27;        // elem0 [27:31]
    uint  field10;        // elem1 [0:9]
    uint  field7;         // elem1 [10:16]
    uint  flags28;        // elem2 [28:31]
    uint  record_index;   // the parallel +448 buffer's word
};

uint QuantizeBary(float b)
{
    return min((uint)(saturate(b) * 2047.0 + 0.5), 2047u);
}

uint PackElem0(in Hit h)
{
    uint bits = (f32tof16(h.distance) & 0x7FFFu);          // [0:14]
    bits |= ((h.flag15 & 1u) << 15);                       // [15]
    bits |= ((QuantizeBary(h.bary_x) & 0x7FFu) << 16);     // [16:26]
    bits |= ((h.flags27 & 0x1Fu) << 27);                   // [27:31]
    return bits;
}

uint PackElem1(in Hit h)
{
    uint bits = (h.field10 & 0x3FFu);                      // [0:9]
    bits |= ((h.field7 & 0x7Fu) << 10);                    // [10:16]
    bits |= ((h.instance & 0x7FFFu) << 17);                // [17:31]
    return bits;
}

uint PackElem2(in Hit h)
{
    uint bits = (QuantizeBary(h.bary_y) & 0x7FFu);         // [0:10]
    bits |= ((h.primitive & 0x1FFFFu) << 11);              // [11:27]
    bits |= ((h.flags28 & 0xFu) << 28);                    // [28:31]
    return bits;
}

// The writer's store: three float4 elements at 3 * pixel, each broadcast.
void StoreRecord(RWBuffer<float4> records, uint pixel, in Hit h)
{
    uint i = 3u * pixel;
    records[i + 0] = asfloat(PackElem0(h)).xxxx;
    records[i + 1] = asfloat(PackElem1(h)).xxxx;
    records[i + 2] = asfloat(PackElem2(h)).xxxx;
}

// Standalone entry for the pass. One thread per VBuffer pixel; a miss is
// encoded by leaving the record zero (the consumer tests the 64-bit value
// against zero before using it).
StructuredBuffer<Hit> Hits : register(t0);
RWBuffer<float4> Records : register(u0);
RWBuffer<float4> RecordIndex : register(u1);
RWBuffer<uint>   Valid : register(u2);

cbuffer Params : register(b0)
{
    uint PixelCount;
};

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint pixel = id.x;
    if (pixel >= PixelCount)
    {
        return;
    }
    Hit h = Hits[pixel];
    if (Valid[pixel] == 0)
    {
        return;
    }
    StoreRecord(Records, pixel, h);
    RecordIndex[pixel] = asfloat(h.record_index).xxxx;
}
