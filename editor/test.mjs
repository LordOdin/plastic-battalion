import test from 'node:test';
import assert from 'node:assert/strict';
import * as T from 'three';
import { compile, pack, readMesh } from './mesh.mjs';

test('world transform, octahedral normals and linear color survive a mesh round trip', () => {
  const root = new T.Group();
  root.position.set(-20, 4, 11);
  const o = new T.Mesh(
    new T.BoxGeometry(3, 6, 12),
    new T.MeshStandardMaterial({ color: 0xd68724, roughness: 0.44, metalness: 0.2 }),
  );
  root.add(o);
  o.rotation.set(0.4, 0.1, -0.7);
  o.scale.set(1, 2, 1);
  const [buf] = compile(root),
    copy = readMesh(buf);
  const p = new T.Vector3(),
    q = new T.Vector3(),
    nm = new T.Matrix3().getNormalMatrix(o.matrixWorld);
  const idx = o.geometry.index;
  for (let i = 0; i < idx.count; i++) {
    p.fromBufferAttribute(o.geometry.attributes.position, idx.getX(i)).applyMatrix4(o.matrixWorld);
    q.fromBufferAttribute(copy.geometry.attributes.position, copy.geometry.index.getX(i));
    assert.ok(p.distanceTo(q) < 0.001);
    p.fromBufferAttribute(o.geometry.attributes.normal, idx.getX(i)).applyNormalMatrix(nm);
    q.fromBufferAttribute(copy.geometry.attributes.normal, copy.geometry.index.getX(i));
    assert.ok(p.distanceTo(q) < 0.001);
  }
  assert.ok(Math.abs(copy.geometry.attributes.color.getX(0) - o.material.color.r) < 0.005);
  assert.ok(Math.abs(copy.material.roughness - 0.44) < 0.004);
});
test('splits large static assets on triangles and omits invisible children', () => {
  const g = new T.Group(),
    o = new T.Mesh(new T.PlaneGeometry(200, 160, 301, 282), new T.MeshStandardMaterial());
  o.rotateX(-Math.PI / 2);
  g.add(o);
  const hidden = o.clone();
  hidden.visible = false;
  g.add(hidden);
  const chunks = compile(g);
  assert.equal(chunks.length, 2);
  assert.equal(
    chunks.reduce((n, c) => n + readMesh(c).geometry.index.count, 0),
    301 * 282 * 6,
  );
});
test('map includes typed collision and a valid PSH1 payload', () => {
  const chunks = compile(new T.Mesh(new T.BoxGeometry(), new T.MeshStandardMaterial()));
  const data = new DataView(pack(chunks, [{ shape: 'circle', x: 5, z: -1, width: 12, depth: 12, angle: 0 }]));
  assert.equal(data.getUint32(0, true), 0x314d4250);
  assert.equal(data.getUint32(12, true), 1);
  assert.equal(data.getFloat32(24, true), 6);
  assert.equal(data.getUint32(40, true), 0x31485350);
  assert.throws(() => readMesh(new ArrayBuffer(4)));
  assert.throws(() => compile(new T.Group()));
});
import { bake, cell, findPath, simple } from './nav.mjs';
import { readFileSync } from 'node:fs';
const yard = () =>
  JSON.parse(readFileSync(new URL('../art/hosepipe_hollow/Hosepipe Hollow.workshop', import.meta.url)));

test('standard and enlarged navigation layouts survive export without scaling unit clearance', () => {
  const chunks = compile(new T.Mesh(new T.BoxGeometry(), new T.MeshStandardMaterial()));
  for (const scale of [1, 2]) {
    const nav = bake({
      mapScale: scale,
      markers: [
        { type: 'green', x: -119 * scale, z: 0 },
        { type: 'tan', x: 119 * scale, z: 0 },
        { type: 'pile', x: 0, z: 0 },
      ],
      blocks: [],
      areas: [],
    });
    assert.deepEqual(nav.errors, []);
    assert.equal(nav.state[nav.cell(4, 0)], 2);
    assert.notEqual(nav.state[nav.cell(8, 0)], 2);
    assert.equal(nav.danger.length, 13500 * scale * scale);
    const data = new DataView(pack(chunks, [], nav), 16 + chunks[0].byteLength);
    assert.equal(data.getUint32(0, true), scale === 1 ? 0x3156414e : 0x3256414e);
    if (scale === 2) {
      assert.equal(data.getUint32(4, true), 300);
      assert.equal(data.getUint32(8, true), 180);
    }
    assert.equal(data.getFloat32(scale === 1 ? 4 : 12, true), -119 * scale);
  }
});

test('all yard bridges admit a route when the other two are closed', () => {
  for (const z of [-116, 0, 116]) {
    const { state, danger, errors, W, H, cell } = bake(yard());
    assert.deepEqual([W, H], [300, 180]);
    assert.deepEqual(errors, []);
    for (let y = 1 - H; y < H; y += 2) if (Math.abs(y - z) > 18) state[cell(1, y)] = 2;
    assert.ok(findPath(state, danger, cell(-238, 0), cell(238, 0)).length);
  }
});
test('danger changes the preferred route without becoming a wall', () => {
  const d = {
    blocks: [],
    markers: [
      { type: 'green', x: -50, z: 0 },
      { type: 'tan', x: 50, z: 0 },
    ],
    areas: [],
  };
  const fast = bake(d);
  d.areas.push({
    type: 'danger',
    cost: 50,
    points: [
      [-20, -8],
      [20, -8],
      [20, 8],
      [-20, 8],
    ],
  });
  const safe = bake(d);
  assert.ok(safe.route.some((p) => Math.abs(p[1]) > 8));
  assert.ok(!fast.route.some((p) => Math.abs(p[1]) > 8));
  assert.notEqual(safe.state[cell(1, 1)], 2);
  d.areas[0].type = 'cut';
  assert.equal(bake(d).state[cell(1, 1)], 2);
  d.markers[0].x = 0;
  assert.ok(bake(d).errors.length);
  assert.equal(
    simple([
      [0, 0],
      [1, 4],
      [4, 0],
      [0, 4],
    ]),
    false,
  );
});

import { frustumHeight, requiredHeight, setFraming } from './view.mjs';

test('perspective and top framing keep the target and scale across view switches', () => {
  const perspective = new T.PerspectiveCamera(48, 1.35, 0.04, 6000);
  const top = new T.OrthographicCamera(-162, 162, 120, -120, 0.1, 5000);
  const target = new T.Vector3(-64, 4, 29);
  const orbit = {
    target,
    update() {
      this.object.lookAt(target);
    },
  };
  const box = new T.Box3(
    target.clone().sub(new T.Vector3(24, 40, 6)),
    target.clone().add(new T.Vector3(24, 40, 6)),
  );
  const dir = new T.Vector3(1, 2, 3).normalize();
  perspective.position.copy(target).add(dir);
  perspective.lookAt(target);
  const height = requiredHeight(perspective, box, perspective.aspect);
  for (const cam of [perspective, top, perspective]) {
    orbit.object = cam;
    setFraming(cam, orbit, cam === top ? new T.Vector3(0, 1, 0.000001).normalize() : dir, height);
    assert.ok(Math.abs(frustumHeight(cam, cam.position.distanceTo(target)) - height) < 0.001);
    const p = target.clone().project(cam);
    assert.ok(Math.abs(p.x) + Math.abs(p.y) < 0.00001);
    if (cam === perspective) {
      for (const x of [box.min.x, box.max.x])
        for (const y of [box.min.y, box.max.y])
          for (const z of [box.min.z, box.max.z]) {
            const corner = new T.Vector3(x, y, z).project(cam);
            assert.ok(Math.max(Math.abs(corner.x), Math.abs(corner.y)) < 0.85);
          }
    }
  }
});
