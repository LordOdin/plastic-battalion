#include "lens.slang"

float3 film(float3 c)
{
    float3 mixed = float3(dot(c, float3(0.90, 0.07, 0.03)), dot(c, float3(0.05, 0.90, 0.05)), dot(c, float3(0.04, 0.08, 0.88)));
    float3 t = pow(max(mixed, 0.0), 1.32);
    t = t / (t + 0.46) * 1.04;
    float grey = dot(t, float3(0.2126, 0.7152, 0.0722));
    return saturate(lerp(grey, t, 1.16));
}

[shader("fragment")]
float4 fragment_main(float4 p : SV_Position) : SV_Target
{
    Globals* g = push.globals;
    float2 uv = p.xy / g.resolution;
    float3 sharp = textures[HDR].SampleLevel(point_clamp, uv, 0).rgb;
    float depth = textures[DEPTH].SampleLevel(point_clamp, uv, 0).r;
    float3 c = sharp;
    if (g.aperture > 0.0)
    {
        float4 soft = textures[LENS].SampleLevel(linear_clamp, uv, 0);
        float blur = max(abs(blur_of(depth)), soft.a);
        c = lerp(sharp, soft.rgb, smoothstep(0.35, 1.6, blur));
    }
    c = lerp(c, textures[BLOOM].SampleLevel(linear_clamp, uv, 0).rgb, 0.055);
    float2 off = (uv - 0.5) * float2(g.resolution.x / g.resolution.y, 1.0);
    c *= 1.0 - dot(off, off) * 0.28;
    c = film(c * 1.0);
    c = select(c < 0.0031308, c * 12.92, 1.055 * pow(c, 1.0 / 2.4) - 0.055);
    return float4(c + (grain(p.xy + g.time * 37.0 % 64.0) - 0.5) / 255.0, 1.0);
}
