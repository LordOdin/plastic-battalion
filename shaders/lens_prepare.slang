#include "lens.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    float2 uv = (id + 0.5) / push.globals.half_resolution;
    if (any(uv > 1.0))
        return;
    float3 c = textures[HDR].SampleLevel(linear_clamp, uv, 0).rgb;
    float4 z = textures[DEPTH].GatherRed(point_clamp, uv);
    float nearest = max(max(z.x, z.y), max(z.z, z.w));
    images[push.target][id] = float4(min(c, 60.0), blur_of(nearest));
}
