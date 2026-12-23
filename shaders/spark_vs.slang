#include "common.slang"
#include "spark_io.slang"

[shader("vertex")]
SparkVarying vertex_main(uint id : SV_VulkanVertexID)
{
    Globals* g = push.globals;
    Spark s = ((Spark*)push.instances)[id / 6];
    uint k = id % 6;
    uint corner = k == 0 ? 0 : k == 1 ? 1 : k == 2 ? 2 : k == 3 ? 2 : k == 4 ? 1 : 3;
    float2 way = float2(corner & 1, corner >> 1) * 2.0 - 1.0;
    float3 along = s.b - s.a;
    float size = length(along);
    along /= max(size, 1e-4);
    // Medic pulse strokes follow the screen axes as the camera orbits.
    if (s.spare != 0.0)
        along = normalize(s.spare > 0.0 ? g.right : g.up);
    float3 middle = (s.a + s.b) * 0.5;
    float3 side = normalize(cross(along, middle - g.eye) + 1e-5);
    float pixel = length(middle - g.eye) * g.up_slope * 2.0 / g.resolution.y;
    float width = max(s.width, pixel * 0.9);
    float reach = size * 0.5 / width;
    SparkVarying o;
    o.at = float2(way.x * (reach + 1.0), way.y);
    o.reach = reach;
    o.color = float4(s.color, s.strength * saturate(s.width / width + 0.25));
    o.clip = mul(g.view_projection, float4(middle + along * (o.at.x * width) + side * (way.y * width), 1.0));
    return o;
}
