#include "common.slang"

float3 view_position(int2 pixel)
{
    Globals* g = push.globals;
    pixel = clamp(pixel, 0, int2(g.resolution) - 1);
    float z = view_depth(textures[DEPTH].Load(int3(pixel, 0)).r);
    float2 uv = (float2(pixel) + 0.5) / g.resolution;
    float2 ndc = uv * 2.0 - 1.0;
    return float3(ndc.x * length(g.right), -ndc.y * length(g.up), 1.0) * z;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    if (any(id >= uint2(g.half_resolution)))
        return;
    // Evaluate at half rate, but reconstruct from actual full-resolution pixels.
    int2 pixel = int2(id) * 2;
    float3 p = view_position(pixel);
    if (p.z > 1000.0)
    {
        images[push.target][id] = float4(1.0, min(p.z, 65504.0), 0.0, 0.0);
        return;
    }
    float3 l = p - view_position(pixel - int2(1, 0));
    float3 r = view_position(pixel + int2(1, 0)) - p;
    float3 u = p - view_position(pixel - int2(0, 1));
    float3 d = view_position(pixel + int2(0, 1)) - p;
    float3 dx = pixel.x > 0 && (pixel.x + 1 >= g.resolution.x || abs(l.z) < abs(r.z)) ? l : r;
    float3 dy = pixel.y > 0 && (pixel.y + 1 >= g.resolution.y || abs(u.z) < abs(d.z)) ? u : d;
    float3 n = cross(dx, dy);
    n = dot(n, n) > 1e-18 ? normalize(n) : float3(0, 0, -1);
    if (dot(n, p) > 0.0)
        n = -n;
    float3 v = -normalize(p);

    // Keep a useful footprint on the pavement at tactical zoom, and put
    // most samples close enough to resolve studs and window recesses.
    float footprint = 2.0 * p.z * length(g.up) / g.resolution.y;
    float reach = clamp(3.8 + footprint * 12.0, 3.8, 8.0);
    float pixels = min(reach / footprint, 120.0);
    float turn = (((id.x + id.y & 3) << 2) + (id.x & 3)) / 16.0;
    float jitter = (id.y - id.x & 3) * 0.25;
    float open = 0.0;
    const int slices = 3;
    const int steps = 6;
    for (int slice = 0; slice < slices; slice++)
    {
        float phi = PI / slices * (slice + turn);
        float2 way = float2(cos(phi), sin(phi));
        float3 along = float3(way.x, -way.y, 0.0);
        float3 ortho = along - dot(along, v) * v;
        float3 axis = normalize(cross(along, v));
        float3 flat_n = n - axis * dot(n, axis);
        float len = length(flat_n);
        float gamma = sign(dot(ortho, flat_n)) * acos(clamp(dot(flat_n, v) / max(len, 1e-4), -1.0, 1.0));
        float2 horizon = float2(cos(gamma + PI * 0.5), cos(gamma - PI * 0.5));
        for (int side = 0; side < 2; side++)
        {
            float best = side == 0 ? horizon.x : horizon.y;
            float low = best;
            for (int s = 0; s < steps; s++)
            {
                float t = (s + jitter + 0.1) / steps;
                int2 offset = int2(round(way * (t * t * pixels + 1.0)));
                float3 q = view_position(pixel + (side == 0 ? offset : -offset)) - p;
                float span = max(length(q), 1e-5);
                // Reject samples on the receiver plane, including rounded
                // pixel offsets that fall outside the ideal slice.
                float weight = saturate((dot(n, q) / span - 0.025) * 8.0);
                weight *= saturate(1.0 - span * span / (reach * reach));
                best = max(best, lerp(low, dot(q / span, v), weight));
            }
            if (side == 0)
                horizon.x = best;
            else
                horizon.y = best;
        }
        float h1 = gamma + clamp(acos(clamp(horizon.x, -1.0, 1.0)) - gamma, -PI * 0.5, PI * 0.5);
        float h0 = gamma + clamp(-acos(clamp(horizon.y, -1.0, 1.0)) - gamma, -PI * 0.5, PI * 0.5);
        float a = -cos(2.0 * h0 - gamma) + cos(gamma) + 2.0 * h0 * sin(gamma);
        float b = -cos(2.0 * h1 - gamma) + cos(gamma) + 2.0 * h1 * sin(gamma);
        open += len * 0.25 * (a + b);
    }
    images[push.target][id] = float4(saturate(open / slices), min(p.z, 65504.0), 0.0, 0.0);
}
