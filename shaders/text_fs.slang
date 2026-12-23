#include "text_io.slang"

bool lit(uint2 bits, int2 c)
{
    if (any(c < 0) || c.x > 4 || c.y > 6)
        return false;
    uint i = c.x * 7 + c.y;
    return ((i < 32 ? bits.x >> i : bits.y >> (i - 32)) & 1) != 0;
}

[shader("fragment")]
float4 fragment_main(TextVarying v) : SV_Target
{
    static const float3 colors[6] = { float3(0.78, 1.0, 0.45), float3(1.0, 0.98, 0.92), float3(0.02, 0.025, 0.02), float3(0.95, 0.74, 0.42), float3(1.0, 0.25, 0.16), float3(0.35, 0.68, 1.0) };
    if ((v.bits.y >> 31) != 0)
        return float4(colors[min(v.bits.y >> 8 & 7, 5)], float(v.bits.y & 255) / 255.0);
    int2 c = int2(floor(v.cell));
    if ((v.bits.y & (1u << 27)) != 0)
        return lit(v.bits, c) ? float4(colors[min(v.bits.y >> 8 & 7, 5)], 1.0) : float4(0.025, 0.04, 0.03, 0.88);
    if (lit(v.bits, c))
        return float4(1.0, 0.98, 0.92, (v.bits.y >> 29 & 1) != 0 ? 0.35 : 1.0);
    if ((v.bits.y >> 30 & 1) != 0)
        return float4(0.0);
    return float4(0.0, 0.0, 0.0, 0.45);
}
