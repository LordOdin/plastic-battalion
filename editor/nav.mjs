// One navigation cell spans 2 × 2 engine centimeters. Rows increase toward +Z.
export function grid(scale = 1) {
  if (scale !== 1 && scale !== 2) throw Error('Unsupported map size.');
  const W = 150 * scale,
    H = 90 * scale;
  return {
    scale,
    W,
    H,
    N: W * H,
    center: (i) => [(i % W) * 2 - W + 1, Math.floor(i / W) * 2 - H + 1],
    cell: (x, z) => Math.floor((x + W) / 2) + Math.floor((z + H) / 2) * W,
  };
}
// Keep standard-sized map scripts compatible.
export const { W, H, N, cell, center } = grid();
export const kinds = { walk: 'Walkable', cut: 'Exclusion', danger: 'Danger' };
export function contains(poly, x, z) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [a, b] = poly[i],
      [c, d] = poly[j];
    if (b > z !== d > z && x < ((c - a) * (z - b)) / (d - b) + a) inside = !inside;
  }
  return inside;
}
export function simple(points) {
  const side = ([a, b], [c, d], [x, y]) => (c - a) * (y - b) - (d - b) * (x - a);
  const n = points.length;
  let area = 0;
  for (let i = 0; i < n; i++) {
    const a = points[i],
      b = points[(i + 1) % n];
    area += a[0] * b[1] - a[1] * b[0];
    if (a[0] === b[0] && a[1] === b[1]) return false;
    for (let j = i + 2; j < n; j++) {
      if (i === 0 && j === n - 1) continue;
      const c = points[j],
        d = points[(j + 1) % n];
      if (
        Math.max(a[0], b[0]) < Math.min(c[0], d[0]) ||
        Math.max(c[0], d[0]) < Math.min(a[0], b[0]) ||
        Math.max(a[1], b[1]) < Math.min(c[1], d[1]) ||
        Math.max(c[1], d[1]) < Math.min(a[1], b[1])
      )
        continue;
      if (side(a, b, c) * side(a, b, d) <= 0 && side(c, d, a) * side(c, d, b) <= 0) return false;
    }
  }
  return Math.abs(area) > 1;
}
function merge(binary, { W, H }) {
  const boxes = [];
  let prev = new Map();
  for (let row = 0; row < H; row++) {
    const next = new Map();
    for (let col = 0; col < W; ) {
      if (!binary[row * W + col]) {
        col++;
        continue;
      }
      const start = col;
      while (col < W && binary[row * W + col]) col++;
      const key = start + '-' + col;
      let b = prev.get(key);
      if (b) {
        b.depth += 2;
        b.z += 1;
      } else {
        b = { shape: 'rect', x: start + col - W, z: 2 * row - H + 1, width: 2 * (col - start), depth: 2, angle: 0 };
        boxes.push(b);
      }
      next.set(key, b);
    }
    prev = next;
  }
  return boxes;
}
export function covers(b, x, z, r = 1.5) {
  const u = x - b.x,
    v = z - b.z;
  if (b.shape === 'circle') return u * u + v * v < (b.width / 2 + r) ** 2;
  const c = Math.cos(b.angle),
    s = Math.sin(b.angle);
  return Math.abs(u * c - v * s) < b.width / 2 + r && Math.abs(v * c + u * s) < b.depth / 2 + r;
}
export function bake(doc) {
  const layout = grid(doc.mapScale);
  const { W, H, N, center, cell } = layout;
  const areas = doc.areas ?? [],
    hulls = areas.filter((a) => a.type === 'walk'),
    cuts = areas.filter((a) => a.type === 'cut'),
    hazards = areas.filter((a) => a.type === 'danger');
  const off = new Uint8Array(N),
    danger = new Uint8Array(N),
    state = new Uint8Array(N),
    errors = [];
  const homes = ['green', 'tan'].map((type) => doc.markers.find((m) => m.type === type));
  const piles = doc.markers.filter((m) => m.type === 'pile');
  if (piles.length > 64) errors.push('Maximum of 64 brick stacks.');
  if (areas.some((a) => !simple(a.points))) errors.push('Correct overlapping polygon edges.');
  for (let i = 0; i < N; i++) {
    const [x, z] = center(i);
    const inside = (a) => contains(a.points, x, z);
    off[i] = (hulls.length > 0 && !hulls.some(inside)) || cuts.some(inside);
    for (const a of hazards) if (inside(a)) danger[i] = Math.max(danger[i], a.cost ?? 40);
  }
  const blocks = [...doc.blocks, ...merge(off, layout)];
  if (blocks.length > 512) errors.push('Simplify areas to fit 512 collision shapes.');
  if (blocks.some((b) => !(b.width > 0 && b.depth > 0))) errors.push('Blocker dimensions must be positive.');
  for (const [j, m] of homes.entries()) {
    const team = j ? 'Tan' : 'Green';
    if (!m) {
      errors.push('Place the ' + team + ' spawn.');
      continue;
    }
    if (Math.abs(m.x) > W - 10 || Math.abs(m.z) > H - 10 || blocks.some((b) => covers(b, m.x, m.z, 7.5)))
      errors.push(team + ' HQ needs clear ground.');
  }
  if (homes.every(Boolean) && Math.hypot(homes[0].x - homes[1].x, homes[0].z - homes[1].z) < 24)
    errors.push('Move the spawns farther apart.');
  for (const [i, p] of piles.entries()) {
    if (
      Math.abs(p.x) > W - 5 ||
      Math.abs(p.z) > H - 5 ||
      blocks.some((b) => covers(b, p.x, p.z, 5)) ||
      homes.some((m) => m && Math.hypot(m.x - p.x, m.z - p.z) < 14) ||
      piles.slice(0, i).some((q) => Math.hypot(q.x - p.x, q.z - p.z) < 11)
    )
      errors.push(p.name + ' overlaps a blocker or starting site.');
  }
  const walls = blocks.concat(piles.map((p) => ({ ...p, shape: 'circle', width: 10 })));
  for (let i = 0; i < N; i++) {
    const [x, z] = center(i);
    if (Math.abs(x) > W - 2 || Math.abs(z) > H - 2 || walls.some((b) => covers(b, x, z))) state[i] = 2;
    else state[i] = walls.some((b) => covers(b, x, z, 7.5)) ? 1 : 0;
  }
  let route = [];
  if (!errors.length) {
    route = findPath(state, danger, ...homes.map((p) => cell(p.x, p.z)));
    if (!route.length) errors.push('No route between spawns.');
  }
  return { ...layout, state, danger, blocks, homes, piles, errors, route };
}
// Eight directions, no diagonal corner cutting. A binary heap keeps interactive previews cheap.
export function findPath(state, danger, from, to) {
  const { W, N, center } = grid(state.length === grid(2).N ? 2 : 1);
  if (state.length !== N || danger.length !== N) throw Error('Invalid navigation grid dimensions.');
  const heap = [],
    cost = new Float64Array(N).fill(Infinity),
    prev = new Int32Array(N).fill(-1);
  if (state[from] === 2 || state[to] === 2) return [];
  function push(at, value) {
    let i = heap.length;
    heap.push(null);
    while (i && heap[(i - 1) >> 1][0] > value) {
      heap[i] = heap[(i - 1) >> 1];
      i = (i - 1) >> 1;
    }
    heap[i] = [value, at];
  }
  cost[from] = 0;
  push(from, 0);
  while (heap.length) {
    const [d, i] = heap[0],
      last = heap.pop();
    if (heap.length) {
      let a = 0;
      while (2 * a + 1 < heap.length) {
        let child = 2 * a + 1;
        if (child + 1 < heap.length && heap[child + 1][0] < heap[child][0]) child++;
        if (heap[child][0] >= last[0]) break;
        heap[a] = heap[child];
        a = child;
      }
      heap[a] = last;
    }
    if (d !== cost[i]) continue;
    if (i === to) {
      const pts = [];
      for (let k = i; k !== -1; k = prev[k]) pts.push(center(k));
      return pts.reverse();
    }
    for (const dx of [-1, 0, 1])
      for (const dz of [-1, 0, 1]) {
        const j = i + dx + W * dz,
          diag = dx && dz;
        if (
          (!dx && !dz) ||
          (i % W) + dx < 0 ||
          (i % W) + dx >= W ||
          j < 0 ||
          j >= N ||
          state[j] === 2 ||
          (diag && (state[i + dx] === 2 || state[i + W * dz] === 2))
        )
          continue;
        const nd = d + (diag ? 14 : 10) + 4 * state[j] + danger[j];
        if (nd >= cost[j]) continue;
        prev[j] = i;
        cost[j] = nd;
        push(j, nd);
      }
  }
  return [];
}
