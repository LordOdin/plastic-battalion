struct Globals
{
    float4x4 view_projection;
    float4x4 sun_projection;
    float3 eye;
    float near;
    float3 right;
    float time;
    float3 up;
    float focus;
    float3 forward;
    float aperture;
    float3 sun_direction;
    float sun_texel;
    float3 sun_color;
    float sun_range;
    float2 resolution;
    float2 half_resolution;
    float4 irradiance[9];
    float tick_blend;
    uint unit_count;
    uint prop_count;
    float side_slope;
    float up_slope;
    float shadow_reach;
    float2 marker;
    float marker_age;
    float marker_kind;
    float2 chosen;
    float chosen_radius;
    float map_sun;
};

struct Vertex
{
    uint words[5];
};

struct Instance
{
    float3 position;
    float scale;
    float4 rotation;
    float3 tint;
    uint kind;
};

struct Unit
{
    float2 from;
    float2 to;
    uint facing_from;
    uint facing_to;
    uint stride;
    uint info;
};

struct Draw
{
    uint index_count;
    uint instance_count;
    uint first_index;
    int vertex_offset;
    uint first_instance;
};

struct Glyph
{
    float2 position;
    uint2 bits;
};

struct Spark
{
    float3 a;
    float width;
    float3 b;
    float strength;
    float3 color;
    float spare;
};

struct Push
{
    Globals* globals;
    Vertex* vertices;
    Instance* instances;
    uint* list;
    float3 center;
    float extent;
    uint source;
    uint target;
    float2 size;
};

[[vk::push_constant]] Push push;

[[vk::binding(0, 0)]] Texture2D textures[32];
[[vk::binding(1, 0)]] TextureCube cubes[2];
[[vk::binding(2, 0)]] RWTexture2D<float4> images[32];
[[vk::binding(3, 0)]] SamplerState linear_clamp;
[[vk::binding(4, 0)]] SamplerState linear_repeat;
[[vk::binding(5, 0)]] SamplerComparisonState shadow_compare;
[[vk::binding(6, 0)]] SamplerState point_clamp;

static const uint WOOD_COLOR = 0;
static const uint WOOD_NORMAL = 1;
static const uint SHADOW = 2;
static const uint DEPTH = 3;
static const uint AO_RAW = 4;
static const uint AO = 5;
static const uint HDR = 6;
static const uint LENS_SHARP = 7;
static const uint LENS = 8;
static const uint BLOOM = 9;
static const uint BLOOM_LEVELS = 5;

static const float PI = 3.14159265;

uint pick(uint index)
{
    return push.source != 0 ? push.list[index] : index;
}

float3 rotate(float4 q, float3 v)
{
    float3 t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

float snorm16(uint v)
{
    return float(int(v << 16) >> 16) / 32767.0;
}

float3 vertex_local(Vertex v)
{
    float3 q = float3(snorm16(v.words[0]), snorm16(v.words[0] >> 16), snorm16(v.words[1]));
    return q * push.extent + push.center;
}

float3 vertex_normal(Vertex v)
{
    float2 e = float2(snorm16(v.words[2]), snorm16(v.words[2] >> 16));
    float3 n = float3(e.x, 1.0 - abs(e.x) - abs(e.y), e.y);
    float t = max(-n.y, 0.0);
    n.x += n.x >= 0.0 ? -t : t;
    n.z += n.z >= 0.0 ? -t : t;
    return normalize(n);
}

float4 unorm8(uint v)
{
    return float4(v & 255, v >> 8 & 255, v >> 16 & 255, v >> 24) / 255.0;
}

// Building vertex thickness holds a one-based brick ID. Surface.w is the
// distance to the covering brick, zero for exposed parts, 255 for equipment.
// Keep the same visibility test in color, depth and shadow passes.
static const uint BUILDING = 32;
float3 assembled(Instance i, Vertex v)
{
    uint range = v.words[4] >> 24;
    if ((i.kind & BUILDING) != 0)
    {
        uint next = i.kind >> 16; // Zero denotes a complete building or placement preview.
        uint id = v.words[1] >> 16;
        if (range == 255)
            return next == 0 ? vertex_local(v) : float3(0);
        if ((next != 0 && id >= next) || (range != 0 && (next == 0 || id + range < next)))
            return float3(0);
    }
    else if ((i.kind & 16) != 0 && range != 0)
    {
        uint stage = (i.kind >> 16) == 0 ? 15 : (i.kind >> 16);
        uint until = range >> 4;
        if (stage < (range & 15) || (until != 0 && stage >= until))
            return float3(0, 0, 0);
    }
    return vertex_local(v);
}

float3 place(Instance i, float3 local)
{
    return i.position + rotate(i.rotation, local * i.scale);
}

float grain(float2 pixel)
{
    return frac(52.9829189 * frac(dot(pixel, float2(0.06711056, 0.00583715))));
}

float hash(float2 p)
{
    float3 q = frac(float3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

float hash3(float3 p)
{
    p = frac(p * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return frac((p.x + p.y) * p.z);
}

float value_noise(float3 p)
{
    float3 i = floor(p);
    float3 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    float4 a = float4(hash3(i), hash3(i + float3(1, 0, 0)), hash3(i + float3(0, 1, 0)), hash3(i + float3(1, 1, 0)));
    float4 b = float4(hash3(i + float3(0, 0, 1)), hash3(i + float3(1, 0, 1)), hash3(i + float3(0, 1, 1)), hash3(i + float3(1, 1, 1)));
    float4 c = lerp(a, b, f.z);
    float2 d = lerp(c.xz, c.yw, f.x);
    return lerp(d.x, d.y, f.y);
}

float view_depth(float d)
{
    return push.globals.near / max(d, 1e-6);
}
