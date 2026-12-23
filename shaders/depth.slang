#include "common.slang"

[shader("vertex")]
float4 vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID) : SV_Position
{
    Instance i = push.instances[pick(index)];
    precise float4 p = mul(push.globals.view_projection, float4(place(i, assembled(i, push.vertices[id])), 1.0));
    return p;
}
