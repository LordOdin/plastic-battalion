#include "lens.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    float2 texel = 1.0 / push.globals.half_resolution;
    float2 uv = (id + 0.5) * texel;
    if (any(uv > 1.0))
        return;
    float4 center = textures[LENS_SHARP].SampleLevel(point_clamp, uv, 0);
    float reach = push.globals.half_resolution.y * 0.016;
    float3 sum = center.rgb;
    float weight = 1.0;
    float widest = abs(center.a);
    float turn = grain(id) * 6.2831853;
    for (uint i = 0; i < 36; i++)
    {
        float r = sqrt((i + 0.5) / 36.0) * reach;
        float a = i * 2.39996323 + turn;
        float4 s = textures[LENS_SHARP].SampleLevel(linear_clamp, uv + float2(cos(a), sin(a)) * r * texel, 0);
        float size = s.a > center.a ? min(abs(s.a), abs(center.a)) : abs(s.a);
        float w = saturate(size - r + 1.0) / max(size * size * 0.05, 1.0);
        sum += s.rgb * w;
        weight += w;
        if (s.a < 0.0)
            widest = max(widest, saturate(-s.a - r + 1.0) * -s.a);
    }
    images[push.target][id] = float4(sum / weight, widest);
}
