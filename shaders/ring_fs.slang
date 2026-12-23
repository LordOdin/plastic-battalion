#include "common.slang"
#include "ring_io.slang"

[shader("fragment")]
float4 fragment_main(RingVarying v) : SV_Target
{
    float r = length(v.at);
    float soft = max(fwidth(r), 0.02);
    float width = max(abs(v.shape.x), soft);
    float line = smoothstep(1.0 + soft, 1.0, r) * smoothstep(1.0 - width - soft, 1.0 - width, r);
    if (v.shape.x < 0.0)
        return float4(float3(1.85, 1.23, 0.23), line * v.shape.y);
    return float4(v.shape.y < 0.0 ? float3(3.0, 0.5, 0.25) : float3(1.5, 2.6, 0.75), max(line, 0.16 * step(r, 1.0)) * abs(v.shape.y));
}
