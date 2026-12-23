struct Bone
{
    float4 turn;
    float3 shift;
    float size;
};

struct Globals
{
    Bone* bones;
    float4* poses;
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
    uint mood;
    uint gun_from;
    uint gun_to;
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

static const uint POSED = 64;
static const uint BONES = 10;

bool posed(Instance i)
{
    return (i.kind & POSED) != 0;
}

float3 pull(uint index, Vertex v, float3 p, bool way)
{
    uint word = v.words[4];
    Bone* bones = push.globals.bones;
    uint own = (index - push.globals.prop_count) * BONES;
    Bone a = bones[own + (word >> 8 & 15)];
    // A rigid vertex has full weight on a and stores 15 for its unused second bone.
    uint other = word >> 12 & 15;
    Bone b = bones[own + (other < BONES ? other : 0)];
    float share = float(word >> 16 & 255) / 255.0;
    precise float3 q = rotate(a.turn, p);
    precise float3 r = rotate(b.turn, p);
    if (!way)
    {
        q = q * a.size + a.shift;
        r = r * b.size + b.shift;
    }
    precise float3 o = q * share + r * (1.0 - share);
    return o;
}


// Building vertex thickness holds a one-based brick ID. Surface.w is the
// distance to the covering brick, zero for exposed parts, 255 for equipment.
// Keep the same visibility test in color, depth and shadow passes.
static const uint BUILDING = 32;
uint damage(Instance i)
{
    return (i.kind & BUILDING) != 0 ? (i.kind >> 10 & 3) : 0;
}

float3 assembled(uint index, Instance i, Vertex v)
{
    if (posed(i))
        return pull(index, v, vertex_local(v), false);
    uint range = v.words[4] >> 24;
    if ((i.kind & BUILDING) != 0)
    {
        // A completed, damaged site reuses the construction ordinal for height.
        uint next = damage(i) == 0 ? i.kind >> 16 : 0;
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

float broken(Instance i, float2 at)
{
    uint stage = damage(i);
    bool tower = (i.kind >> 12 & 15) == 15;
    float side = tower ? 3.5 : float(i.kind >> 12 & 15);
    float tall = float(i.kind >> 16) * 0.01;
    float seed = hash(i.position.xz);
    uint bites = stage == 1 ? 1 : stage == 2 ? 2 : 4;
    float top = tall + 2.0;
    for (uint n = 0; n < bites; n++)
    {
        float turn = 0.785398 + 1.570796 * (floor(seed * 4.0) + float(n * 2 + n / 2));
        float2 center = float2(cos(turn), sin(turn)) * side * 1.25;
        float own = frac(seed * 7.0 + n * 0.37);
        float reach = side * (0.42 + 0.1 * stage + 0.2 * own);
        float floor_at = tall * (0.82 - 0.18 * stage + 0.16 * own);
        top = min(top, floor_at + max(length(at - center) - reach, 0.0) * 3.2);
    }
    float rough = (value_noise(float3(at * 1.1, seed * 40.0)) - 0.5) * 1.3 + (value_noise(float3(at * 2.7, seed * 90.0)) - 0.5) * 0.3;
    if (tower && stage == 3)
        top = tall * lerp(0.58, 0.93, smoothstep(1.7, 2.5, length(at)));
    return max(top + rough, tower ? 6.4 : 0.5);
}

float view_depth(float d)
{
    return push.globals.near / max(d, 1e-6);
}
