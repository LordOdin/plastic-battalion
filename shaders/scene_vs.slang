#include "common.slang"
#include "scene_io.slang"

[shader("vertex")]
Varying vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID)
{
    index = pick(index);
    Vertex v = push.vertices[id];
    Instance i = push.instances[index];
    Varying o;
    // The blended draw is already restricted to the moving brick's index range.
    o.local = push.target != 0 ? vertex_local(v) + float3(0, push.size.x, 0) : assembled(index, i, v);
    precise float3 world = place(i, o.local);
    o.world = world;
    o.clip = mul(push.globals.view_projection, float4(world, 1.0));
    o.local_normal = vertex_normal(v);
    o.normal = rotate(i.rotation, posed(i) ? normalize(pull(index, v, o.local_normal, true)) : o.local_normal);
    o.color = unorm8(v.words[3]);
    o.color.rgb = pow(o.color.rgb, 2.2);
    o.surface = unorm8(v.words[4]);
    if (posed(i))
        o.surface = float4(o.surface.r, 0.0, 1.0, 1.0);
    bool brick = (i.kind & BUILDING) != 0 && (v.words[4] >> 24) != 255;
    o.thickness = brick ? 2.0 : float(v.words[1] >> 16) / 32767.0;
    o.index = index;
    return o;
}
