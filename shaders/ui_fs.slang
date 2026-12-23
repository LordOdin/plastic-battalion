#include "common.slang"
#include "ui_io.slang"

[shader("fragment")]
float4 fragment_main(UiVarying v) : SV_Target
{
    if (any(v.logical < v.bounds.xy) || any(v.logical >= v.bounds.zw)) return float4(0.0);
    // Keep the sprite sheet crisp and preserve glyph coverage at fractional UI scales.
    float4 texel = v.uv.y < 329.0 / 1536.0
        ? textures[14].SampleLevel(point_clamp, v.uv, 0)
        : textures[14].SampleLevel(linear_clamp, v.uv, 0);
    float4 c = texel * v.colour;
    return float4(c.rgb / max(c.a, 0.001), c.a);
}
