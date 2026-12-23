#include "common.slang"
#include "text_io.slang"

[shader("vertex")]
TextVarying vertex_main(uint id : SV_VulkanVertexID)
{
    Glyph glyph = ((Glyph*)push.instances)[id / 6];
    uint corner = id % 6 == 0 ? 0 : id % 6 == 1 ? 1 : id % 6 == 2 ? 2 : id % 6 == 3 ? 2 : id % 6 == 4 ? 1 : 3;
    float2 way = float2(corner & 1, corner >> 1);
    float2 cell = way * float2(7.0, 9.0) - 1.0;
    if ((glyph.bits.y >> 31) != 0)
        cell = way * float2(glyph.bits.x & 0xffff, glyph.bits.x >> 16) / push.extent;
    TextVarying o;
    o.cell = cell;
    o.bits = glyph.bits;
    float pixel = (glyph.bits.y & 0x90000000) == 0x10000000 ? max(1.0, push.extent - 1.0) : push.extent;
    o.clip = float4((glyph.position + cell * pixel) / push.globals.resolution * 2.0 - 1.0, 0.0, 1.0);
    return o;
}
