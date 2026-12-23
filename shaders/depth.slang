#include "common.slang"

[shader("vertex")]
float4 vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID) : SV_Position
{
    index = pick(index);
    Instance i = push.instances[index];
    precise float4 p = mul(push.globals.view_projection, float4(place(i, assembled(index, i, push.vertices[id])), 1.0));
    return p;
}
