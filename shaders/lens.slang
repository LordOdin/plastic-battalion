#include "common.slang"

float blur_of(float depth)
{
    Globals* g = push.globals;
    float z = view_depth(depth);
    float amount = (z - g.focus) / z * g.aperture;
    return clamp(amount, -1.0, 1.0) * g.half_resolution.y * 0.016;
}
