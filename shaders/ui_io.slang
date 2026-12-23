struct UiVarying
{
    float4 position : SV_Position;
    float2 uv;
    float4 colour;
    float2 logical;
    nointerpolation float4 bounds;
};
