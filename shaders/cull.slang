#include "common.slang"

static const uint FIGURES = 52;
static const uint DEFENSE = 43;
static const uint SPECIALIST = 35;
static const uint POOL = 24;
static const uint CARGO = 20;
static const uint TRUCK = 8;
static const uint SHARD = 11;
static const uint LEVELS = 4;
static const uint BUCKET = 16384;
static const uint FALLEN = 15;

float2 snorm2(uint v)
{
    return float2(snorm16(v), snorm16(v >> 16));
}

float4 multiply(float4 a, float4 b)
{
    return float4(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

float4 spin(float3 axis, float angle)
{
    return float4(axis * sin(angle * 0.5), cos(angle * 0.5));
}

void sort(uint slot, uint figure, float3 middle, float radius)
{
    Globals* g = push.globals;
    Draw* draws = (Draw*)push.list;
    uint* lists = (uint*)(push.list + 4096);
    float3 to = middle - g.eye;
    float along = dot(to, g.forward);
    float3 right = normalize(g.right);
    float3 up = normalize(g.up);
    bool seen = along > -radius
        && abs(dot(to, right)) < along * g.side_slope + radius * sqrt(1.0 + g.side_slope * g.side_slope)
        && abs(dot(to, up)) < along * g.up_slope + radius * sqrt(1.0 + g.up_slope * g.up_slope);
    float size = g.resolution.y / (max(length(to), 1.0) * g.up_slope);
    if ((figure > SHARD && figure <= CARGO) || figure >= DEFENSE)
        size *= 2.6;
    else if (figure > CARGO && figure < SPECIALIST)
        size *= 1.8;
    uint level = size > 170.0 ? 0 : size > 62.0 ? 1 : size > 26.0 ? 2 : 3;
    if (seen)
    {
        uint bucket = figure * LEVELS + level;
        uint spot;
        InterlockedAdd(draws[bucket].instance_count, 1, spot);
        lists[bucket * BUCKET + spot] = slot;
    }
    float4 s = mul(g.sun_projection, float4(middle, 1.0));
    float margin = 1.0 + radius / g.shadow_reach;
    if (abs(s.x) < margin && abs(s.y) < margin)
    {
        uint bucket = (figure + FIGURES) * LEVELS + min(level + 1, 3);
        uint spot;
        InterlockedAdd(draws[bucket].instance_count, 1, spot);
        lists[bucket * BUCKET + spot] = slot;
    }
}

void piece(uint id)
{
    if (id >= push.target)
        return;
    Instance item = ((Instance*)push.vertices)[id];
    if (item.scale <= 0.0)
        return;
    uint figure = item.kind & 255;
    item.kind = (item.kind >> 8 & 3) | (item.kind & 0xffff0000) | (figure > SHARD ? 24 : 8);
    if ((figure > SHARD && figure < 18) || figure >= DEFENSE)
        item.kind |= BUILDING;
    uint slot = push.globals.prop_count + BUCKET + id;
    push.instances[slot] = item;
    if (figure >= DEFENSE)
        sort(slot, figure, item.position + float3(0, 2, 0), 6.0);
    else if (figure == 31 || figure == 32) // Detached turret and tracks
        sort(slot, figure, item.position, item.scale * 6.0);
    else if (figure >= POOL)
        sort(slot, figure, item.position, item.scale * (figure == 30 ? 1.8 : 1.2));
    else if (figure == CARGO)
        sort(slot, figure, item.position + float3(0, 0.5, 0), 1.4);
    else if (figure > SHARD)
        sort(slot, figure, item.position + float3(0, 5, 0), figure == 12 ? 22.0 : 12.0);
    else
        sort(slot, figure, item.position + rotate(item.rotation, float3(0, 3, 0)), 3.4);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint id : SV_DispatchThreadID)
{
    Globals* g = push.globals;
    if (push.source != 0)
    {
        piece(id);
        return;
    }
    if (id >= g.unit_count)
        return;
    Unit u = ((Unit*)push.vertices)[id];
    uint slot = g.prop_count + id;
    uint figure = u.info >> 24 & 15;
    if (figure == FALLEN)
    {
        push.instances[slot].kind = 0;
        return;
    }
    float t = g.tick_blend;
    float2 at = lerp(u.from, u.to, t);
    float2 facing = normalize(lerp(snorm2(u.facing_from), snorm2(u.facing_to), t) + 1e-5);
    float stride = lerp(float(u.stride & 0xffff), float(u.stride >> 16), t) / 2048.0;
    float gait = lerp(float(u.info & 255), float(u.info >> 8 & 255), t) / 255.0;
    uint army = u.info >> 16 & 127;
    // Codes 2..4 are ants, crickets and beetles. Recoil stores scale.
    bool ant = figure >= 2 && figure <= 4 && (u.info >> 31) == 0;
    uint detail = u.info >> 28 & 7;
    float scale = ant ? exp2(float(detail)) : 1.0;
    float kick = ant ? 0.0 : max(float(detail) - t, 0.0) / 7.0;

    float swing = sin(stride * 2.0 * PI);
    float hop = abs(swing);
    if (ant && figure == 3)
        hop *= 3.0;
    if (ant && figure == 4)
        swing *= 0.45;
    bool truck = figure >= TRUCK;
    if (truck)
    {
        hop = 0.0;
        swing = sin(stride * 14.0 * PI + float(id)) * 0.08;
    }
    float lean = swing * 0.17 * gait;
    float3 position = float3(at.x, hop * 0.3 * gait + abs(sin(lean)) * 0.9, at.y);
    float4 turn = spin(float3(0, 1, 0), atan2(facing.x, facing.y) + (truck ? 0.0 : cos(stride * 2.0 * PI) * 0.1 * gait));
    kick *= kick;
    position.xz -= facing * (kick * 0.35);
    float4 rock = multiply(spin(float3(0, 0, 1), lean), spin(float3(1, 0, 0), (truck ? 0.0 : 0.05 * gait) - 0.2 * kick));
    Instance item;
    item.position = position;
    item.scale = scale;
    item.rotation = multiply(turn, rock);
    float shade = 0.92 + 0.16 * hash(float2(id, 3.0));
    item.tint = (army == 0 ? float3(0.075, 0.17, 0.04) : float3(0.56, 0.36, 0.165)) * shade;
    item.kind = (u.info >> 23 & 1) * 2 | (truck ? 12 : 8);
    push.instances[slot] = item;
    // Four-bit unit codes skip the pool and hose meshes between guns and medic.
    bool armor = figure >= 11;
    uint mesh = figure == 14 ? 28 : armor ? CARGO + 1 + (figure - 11) : figure;
    if ((u.info >> 31) != 0)
        mesh = SPECIALIST + figure;
    if (ant)
        mesh = FIGURES - 3 + (figure - 2);
    sort(slot, mesh, position + float3(0, ant ? 1.1 * scale : 2.4, 0), armor ? 5.8 : 3.2 * scale);
}
