#include "common.slang"

static const uint FIGURES = 67;
static const uint ANT = 49;
static const uint SPECIALIST_PARTS = 52;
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
    // Perspective scale depends on view depth. Equally deep units should
    // keep the same detail as they move between the edge and centre.
    float depth = seen ? along : length(to); // Offscreen shadow casters can be behind the eye.
    float size = g.resolution.y / (max(depth, 1.0) * g.up_slope);
    if ((figure > SHARD && figure <= CARGO) || (figure >= DEFENSE && figure < ANT))
        size *= 2.6;
    else if (figure > CARGO && figure < SPECIALIST)
        size *= 1.8;
    // A soldier stands about three of these projected spans tall. Keep
    // the intermediate meshes until roughly 144 and 60 pixels respectively.
    uint level = size > 170.0 ? 0 : size > 48.0 ? 1 : size > 20.0 ? 2 : 3;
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
    // The new solid meshes use the surface alpha byte for material, not build stages.
    bool staged = figure > SHARD && figure < SPECIALIST_PARTS && figure != 19 && (figure < 30 || figure > 34);
    item.kind = (item.kind >> 8 & 3) | (item.kind & 0xfffffc00) | (staged ? 24 : 8);
    if ((figure > SHARD && figure < 18) || (figure >= DEFENSE && figure < ANT))
        item.kind |= BUILDING;
    uint slot = push.globals.prop_count + BUCKET + id;
    push.instances[slot] = item;
    if (figure >= DEFENSE && figure < ANT)
        sort(slot, figure, item.position + float3(0, 2, 0), 6.0);
    else if (figure == 31 || figure == 32) // Detached turret and tracks
        sort(slot, figure, item.position, item.scale * 6.0);
    else if (figure >= SPECIALIST_PARTS)
        sort(slot, figure, item.position + rotate(item.rotation, float3(0, 3, 0)), 3.4);
    else if (figure >= POOL)
        sort(slot, figure, item.position, item.scale * (figure == 30 ? 1.8 : 1.2));
    else if (figure == CARGO)
        sort(slot, figure, item.position + float3(0, 0.5, 0), 1.4);
    else if (figure > SHARD)
        sort(slot, figure, item.position + float3(0, 5, 0), figure == 12 ? 22.0 : 12.0);
    else
        sort(slot, figure, item.position + rotate(item.rotation, float3(0, 3, 0)), 3.4);
}

static const uint HEAD = 13;
static const uint ROWS = 10;
static const uint STEPS = 24;
static const uint IDLES = 3;
static const float ACT = 68.0;

struct Pose
{
    float4 row[ROWS];
};

Pose blend(Pose a, Pose b, float t)
{
    Pose o;
    for (uint i = 0; i < ROWS; i++)
    {
        bool turn = i < 3 || i == 4 || i == 6;
        float4 to = turn && dot(a.row[i], b.row[i]) < 0.0 ? -b.row[i] : b.row[i];
        o.row[i] = lerp(a.row[i], to, t);
        if (turn)
            o.row[i] = normalize(o.row[i]);
    }
    return o;
}

Pose fetch(uint at)
{
    Pose o;
    for (uint i = 0; i < ROWS; i++)
        o.row[i] = push.globals.poses[at + i];
    return o;
}

Pose film(uint at, float t)
{
    float x = saturate(t) * float(STEPS - 1);
    uint i = min(uint(x), STEPS - 2);
    return blend(fetch(at + i * ROWS), fetch(at + i * ROWS + ROWS), x - float(i));
}

float4 undo(float4 q)
{
    return float4(-q.xyz, q.w);
}

float4 facing(float3 forward, float3 up)
{
    float3 z = normalize(forward);
    float3 x = normalize(cross(up, z));
    float3 y = cross(z, x);
    float trace = x.x + y.y + z.z;
    float4 q;
    if (trace > 0.0)
        q = float4(y.z - z.y, z.x - x.z, x.y - y.x, 1.0 + trace);
    else if (x.x > y.y && x.x > z.z)
        q = float4(1.0 + x.x - y.y - z.z, x.y + y.x, z.x + x.z, y.z - z.y);
    else if (y.y > z.z)
        q = float4(x.y + y.x, 1.0 + y.y - x.x - z.z, y.z + z.y, z.x - x.z);
    else
        q = float4(z.x + x.z, y.z + z.y, 1.0 + z.z - x.x - y.y, x.y - y.x);
    return normalize(q);
}

Bone about(float4 turn, float3 from, float3 to)
{
    Bone b;
    b.turn = turn;
    b.shift = to - rotate(turn, from);
    b.size = 1.0;
    return b;
}

float3 apply(Bone b, float3 p)
{
    return rotate(b.turn, p) * b.size + b.shift;
}

void joint(uint id, uint figure, Unit u, float t, float gait, float kick)
{
    Globals* g = push.globals;
    uint rig = uint(g.poses[figure / 4][figure & 3]);
    float4* head = g.poses + rig;
    uint keys = rig + HEAD;
    Pose pose = fetch(keys);
    float ready = lerp(float(u.mood & 255), float(u.mood >> 8 & 255), t) / 255.0;
    float2 act = float2(float(u.mood >> 16 & 255), float(u.mood >> 24));
    ready = ready * ready * (3.0 - 2.0 * ready);
    if (ready < 1.0)
    {
        float beats = 5.0 + floor(3.0 * hash(float2(id, 11.0)));
        float span = 60.0 / beats;
        float beat = g.time / span + hash(float2(id, 5.0));
        float turn = hash(float2(float(id), fmod(floor(beat), beats)));
        float along = frac(beat) * span / 4.2;
        if (turn < 0.62 && along < 1.0)
        {
            uint which = min(uint(turn / 0.62 * float(IDLES)), IDLES - 1);
            pose = blend(pose, film(keys + (3 + which * STEPS) * ROWS, along), 1.0 - 0.75 * gait);
        }
        float breath = sin(g.time * 1.67552 + float(id)) * 0.012;
        pose.row[3].y += breath;
    }
    if (ready > 0.0)
    {
        Pose aim = fetch(keys + ROWS);
        if (act.y > 0.0 && head[0].w > 6.5)
        {
            float from = act.x > act.y ? act.y : act.x;
            aim = film(keys + (3 + IDLES * STEPS) * ROWS, lerp(from, act.y, t) / ACT);
        }
        else
            aim.row[3].z -= kick * 0.16;
        pose = blend(pose, aim, ready);
    }

    Bone* bones = g.bones;
    uint own = id * BONES;
    float3 waist = head[0].xyz;
    float3 neck = head[1].xyz;
    float3 grip = head[2].xyz;
    Bone root = about(float4(0, 0, 0, 1), 0.0, 0.0);
    Bone torso = about(pose.row[0], waist, waist + float3(pose.row[5].w, pose.row[7].w, pose.row[8].w));
    bones[own] = root;
    bones[own + 1] = torso;
    bones[own + 2] = about(multiply(torso.turn, pose.row[1]), neck, apply(torso, neck));
    float4 turn = multiply(torso.turn, pose.row[2]);
    float3 at = apply(torso, waist + pose.row[3].xyz);
    Bone gun;
    gun.turn = turn;
    gun.size = pose.row[3].w;
    gun.shift = at - rotate(turn, grip) * gun.size;
    bones[own + 9] = gun;
    for (uint i = 0; i < 2; i++)
    {
        float4 hold = pose.row[4 + i * 2];
        Bone hand;
        hand.turn = multiply(turn, hold);
        hand.size = 1.0;
        hand.shift = at + rotate(turn, pose.row[5 + i * 2].xyz - rotate(hold, grip));
        float4* arm = head + 3 + i * 5;
        float3 from = apply(torso, arm[0].xyz);
        float3 wrist = apply(hand, arm[1].xyz);
        float upper = length(arm[2].xyz - arm[0].xyz);
        float lower = 0.68;
        float3 way = wrist - from;
        float far = clamp(length(way), 0.1, upper + lower - 0.002);
        way = normalize(way);
        float3 pole = rotate(torso.turn, pose.row[8 + i].xyz);
        float3 aside = normalize(pole - way * dot(pole, way));
        float near = (far * far + upper * upper - lower * lower) / (2.0 * far);
        float3 elbow = from + way * near + aside * sqrt(max(upper * upper - near * near, 0.0));
        float3 plane = cross(elbow - from, wrist - elbow);
        bones[own + 3 + i * 3] = about(multiply(facing(elbow - from, plane), arm[3]), arm[0].xyz, from);
        bones[own + 4 + i * 3] = about(multiply(facing(wrist - elbow, plane), arm[4]), arm[2].xyz, elbow);
        bones[own + 5 + i * 3] = hand;
    }
}

// poses.bin is indexed by upstream rig, independently of our local mesh order.
uint rigFor(uint mesh)
{
    if (mesh <= 1) return mesh;
    if (mesh == SPECIALIST + 3) return 2; // grenadier
    if (mesh == SPECIALIST + 4) return 3; // bazooka
    if (mesh == SPECIALIST + 1) return 4; // gunner
    if (mesh == SPECIALIST) return 5;     // sniper
    if (mesh == SPECIALIST + 7) return 6; // mortar
    return 7;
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
    if (figure == 12) kick *= 0.4; // Tank gun recoils separately.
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
    // Four-bit unit codes skip the pool and hose meshes between guns and medic.
    bool armor = figure >= 11;
    uint mesh = figure == 14 ? 28 : armor ? CARGO + 1 + (figure - 11) : figure;
    if ((u.info >> 31) != 0)
        mesh = SPECIALIST + figure;
    if (ant)
        mesh = ANT + (figure - 2);
    uint rig = rigFor(mesh);
    if (rig < 7)
    {
        item.kind |= POSED;
        joint(id, rig, u, t, gait, kick);
    }
    push.instances[slot] = item;
    sort(slot, mesh, position + float3(0, ant ? 1.1 * scale : 2.4, 0), armor ? 5.8 : 3.2 * scale);
}
