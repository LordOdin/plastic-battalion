struct TextVarying
{
    float4 clip : SV_Position;
    float2 cell : CELL;
    nointerpolation uint2 bits : BITS;
};
