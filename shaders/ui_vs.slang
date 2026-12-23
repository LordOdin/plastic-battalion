#include "common.slang"
#include "ui_io.slang"

struct UiPoint
{
    float x, y, u, v;
    uint rgba;
    int left, top, right, bottom;
};

[shader("vertex")]
UiVarying vertex_main(uint id : SV_VulkanVertexID)
{
    UiPoint p = ((UiPoint*)push.instances)[id];
    UiVarying o;
    o.logical = float2(p.x, p.y);
    o.position = float4(o.logical / push.size * 2.0 - 1.0, 0.0, 1.0);
    o.uv = float2(p.u, p.v);
    o.colour = float4(uint4(p.rgba, p.rgba >> 8, p.rgba >> 16, p.rgba >> 24) & 255) / 255.0;
    o.bounds = float4(p.left, p.top, p.right, p.bottom);
    return o;
}
