// PBM1 bundles independent PSH1 meshes. All transforms baked in engine centimeters.
import * as T from 'three';

const limit = 65535;
const byte = (x) => Math.round(Math.min(1, Math.max(0, x)) * 255);
const gamma = (x) => byte(Math.pow(Math.max(0, x), 1 / 2.2));
function oct(n) {
  let d = Math.abs(n.x) + Math.abs(n.y) + Math.abs(n.z) || 1;
  let x = n.x / d,
    z = n.z / d;
  if (n.y < 0) [x, z] = [(1 - Math.abs(z)) * (x < 0 ? -1 : 1), (1 - Math.abs(x)) * (z < 0 ? -1 : 1)];
  return [Math.round(x * 32767), Math.round(z * 32767)];
}
export function compile(root) {
  const chunks = [],
    bounds = new T.Box3(),
    p = new T.Vector3(),
    normal = new T.Vector3();
  const xyz = new Float32Array(limit * 3),
    raw = new DataView(new ArrayBuffer(limit * 20));
  let count = 0,
    indices = [],
    total = 0;
  function flush() {
    if (!count) return;
    const center = bounds.getCenter(new T.Vector3()).toArray();
    const extent = Math.max(...bounds.getSize(new T.Vector3()).toArray()) * 0.5;
    if (!(extent > 0) || !Number.isFinite(extent) || Math.max(...center.map(Math.abs), extent) > 10000)
      throw Error('Check model dimensions and position. Limit is 10,000 cm.');
    const out = new ArrayBuffer(32 + count * 20 + indices.length * 2),
      v = new DataView(out);
    v.setUint32(0, 0x31485350, true);
    v.setUint32(4, 1, true);
    [...center, extent].forEach((x, i) => v.setFloat32(8 + i * 4, x, true));
    v.setUint32(24, count, true);
    v.setUint32(28, indices.length, true);
    for (let i = 0; i < count; i++)
      for (let j = 0; j < 3; j++)
        raw.setInt16(i * 20 + j * 2, Math.round(((xyz[i * 3 + j] - center[j]) / extent) * 32767), true);
    new Uint8Array(out, 32, count * 20).set(new Uint8Array(raw.buffer, 0, count * 20));
    new Uint16Array(out, 32 + count * 20).set(indices);
    total += out.byteLength;
    if (chunks.length >= 256 || total > 255 * 1024 ** 2)
      throw Error('Map is too large. Simplify meshes or hide some layers.');
    chunks.push(out);
    bounds.makeEmpty();
    count = 0;
    indices = [];
  }
  root.updateWorldMatrix(true, true);
  root.traverseVisible((o) => {
    if (!o.isMesh) return;
    if (o.isSkinnedMesh || o.isInstancedMesh) throw Error('Apply rigs and instances in Blender first.');
    const g = o.geometry;
    if (!g.attributes.normal) g.computeVertexNormals();
    const { position, normal: norm, color } = g.attributes,
      idx = g.index;
    const nm = new T.Matrix3().getNormalMatrix(o.matrixWorld);
    const mirror = o.matrixWorld.determinant() < 0;
    const batches = Array.isArray(o.material) ? g.groups : [{ start: 0, count: idx?.count ?? position.count }];
    for (const group of batches) {
      const mat = Array.isArray(o.material) ? o.material[group.materialIndex] : o.material;
      const c = mat.color ?? new T.Color();
      const lookup = new Map();
      function vertex(k) {
        const id = idx ? idx.getX(k) : k;
        if (lookup.has(id)) return lookup.get(id);
        p.fromBufferAttribute(position, id).applyMatrix4(o.matrixWorld);
        normal.fromBufferAttribute(norm, id).applyNormalMatrix(nm);
        if (!Number.isFinite(p.x + p.y + p.z + normal.x + normal.y + normal.z))
          throw Error('Invalid vertex on ' + o.name);
        bounds.expandByPoint(p);
        p.toArray(xyz, count * 3);
        const a = count * 20,
          [u, v] = oct(normal);
        raw.setUint16(a + 6, 65535, true);
        raw.setInt16(a + 8, u, true);
        raw.setInt16(a + 10, v, true);
        raw.setUint8(a + 12, gamma(c.r * (color ? color.getX(id) : 1)));
        raw.setUint8(a + 13, gamma(c.g * (color ? color.getY(id) : 1)));
        raw.setUint8(a + 14, gamma(c.b * (color ? color.getZ(id) : 1)));
        raw.setUint8(a + 15, 255);
        raw.setUint8(a + 16, byte(mat.roughness ?? 0.6));
        raw.setUint8(a + 17, byte(mat.metalness ?? 0));
        lookup.set(id, count);
        return count++;
      }
      for (let k = group.start; k < group.start + group.count; k += 3) {
        if (count > limit - 3) {
          flush();
          lookup.clear();
        }
        const a = vertex(k),
          b = vertex(k + 1),
          c = vertex(k + 2);
        if (mirror) indices.push(a, c, b);
        else indices.push(a, b, c);
        if (mat.side === T.DoubleSide) indices.push(a, mirror ? b : c, mirror ? c : b);
      }
    }
  });
  flush();
  if (!chunks.length) throw Error('Select visible geometry first.');
  return chunks;
}
// The first visible source with an authored Sun controls map lighting.
// Transform it with the scenery, ignoring translations.
export function mapSun(root) {
  let sun = null;
  root.traverseVisible((o) => {
    const dir = o.userData.pb_sun;
    if (sun || !Array.isArray(dir) || dir.length !== 3 || !dir.every(Number.isFinite)) return;
    o.updateWorldMatrix(true, false);
    sun = new T.Vector3().fromArray(dir).transformDirection(o.matrixWorld);
  });
  return sun;
}
export function pack(chunks, blocks, nav, sun = null) {
  if (blocks.length > 512) throw Error('Limit of 512 blockers reached.');
  const large = nav?.scale === 2;
  const extra = (large ? 8 : 0) + (nav ? 24 + nav.piles.length * 8 + nav.danger.length : 0) + (sun ? 16 : 0);
  const out = new ArrayBuffer(12 + blocks.length * 24 + chunks.reduce((a, b) => a + 4 + b.byteLength, 0) + extra),
    v = new DataView(out);
  let at = 0;
  function uint(n) {
    v.setUint32(at, n, true);
    at += 4;
  }
  uint(0x314d4250);
  uint(chunks.length);
  uint(blocks.length);
  for (const b of blocks) {
    uint(b.shape === 'circle' ? 1 : 0);
    for (const x of [b.x, b.z, b.width / 2, b.depth / 2, b.angle]) {
      if (!Number.isFinite(x) || Math.abs(x) > 10000) throw Error('Invalid collision dimensions');
      v.setFloat32(at, x, true);
      at += 4;
    }
  }
  for (const buf of chunks) {
    uint(buf.byteLength);
    new Uint8Array(out, at, buf.byteLength).set(new Uint8Array(buf));
    at += buf.byteLength;
  }
  if (nav) {
    if (nav.errors.length) throw Error(nav.errors.join(' '));
    uint(large ? 0x3256414e : 0x3156414e);
    if (large) {
      uint(nav.W);
      uint(nav.H);
    }
    const point = (p) => {
      v.setFloat32(at, p.x, true);
      v.setFloat32(at + 4, p.z, true);
      at += 8;
    };
    nav.homes.forEach(point);
    uint(nav.piles.length);
    nav.piles.forEach(point);
    new Uint8Array(out, at).set(nav.danger);
    at += nav.danger.length;
  }
  if (sun) {
    if (!(sun.y > 0 && Math.abs(sun.length() - 1) < 0.001))
      throw Error('The map Sun must be above the horizon.');
    uint(0x314e5553); // SUN1
    for (const component of sun.toArray()) {
      v.setFloat32(at, component, true);
      at += 4;
    }
  }
  return out;
}
export function readMesh(buffer) {
  const v = new DataView(buffer),
    u = (i) => v.getUint32(i, true),
    f = (i) => v.getFloat32(i, true);
  if (u(0) !== 0x31485350 || u(4) < 1) throw Error('Expected a PSH1 mesh.');
  const n = u(24),
    k = u(28),
    base = 24 + 8 * u(4),
    end = base + 20 * n;
  if (n > 65535 || end + 2 * k > buffer.byteLength || k % 3) throw Error('Invalid mesh lengths');
  const pos = [],
    norm = [],
    color = [],
    g = new T.BufferGeometry();
  for (let i = 0; i < n; i++) {
    const a = base + i * 20,
      sn = (j) => v.getInt16(a + j, true) / 32767;
    for (let j = 0; j < 3; j++) {
      pos.push(f(8 + j * 4) + sn(j * 2) * f(20));
      color.push((v.getUint8(a + 12 + j) / 255) ** 2.2);
    }
    let x = sn(8),
      z = sn(10),
      y = 1 - Math.abs(x) - Math.abs(z);
    if (y < 0) [x, z] = [x + (x < 0 ? -y : y), z + (z < 0 ? -y : y)];
    norm.push(...new T.Vector3(x, y, z).normalize().toArray());
  }
  for (const [key, arr] of Object.entries({ position: pos, normal: norm, color }))
    g.setAttribute(key, new T.Float32BufferAttribute(arr, 3));
  g.setIndex(new T.BufferAttribute(new Uint16Array(buffer, end, k), 1));
  return new T.Mesh(
    g,
    new T.MeshStandardMaterial({
      vertexColors: true,
      roughness: v.getUint8(base + 16) / 255,
      metalness: v.getUint8(base + 17) / 255,
    }),
  );
}
