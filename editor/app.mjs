import * as T from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import { compile, mapSun, pack, readMesh } from './mesh.mjs';
import { bake, grid as navigationGrid } from './nav.mjs';
import { planner } from './planner.mjs';
import { flyControls, frustumHeight, requiredHeight, setFraming } from './view.mjs';
const $ = (id) => document.getElementById(id),
  api = window.workshop;
const icon = (name) => '<i data-lucide="' + name + '"></i>',
  icons = () => lucide.createIcons();
const el = (tag, cls = '', text = '') => {
  let e = document.createElement(tag);
  e.className = cls;
  e.textContent = text;
  return e;
};
const click = (id, f) => ($(id).onclick = f);
function status(s) {
  $('status').textContent = s;
  $('status').title = s;
}
let working = false;
async function task(label, fn) {
  if (working) return;
  working = true;
  $('busy').hidden = false;
  $('busy').querySelector('span').textContent = label;
  await new Promise((r) => setTimeout(r, 35));
  try {
    await fn();
  } catch (e) {
    console.error(e);
    status(e.message);
    alert(e.message);
  } finally {
    working = false;
    $('busy').hidden = true;
  }
}
const viewport = $('viewport'),
  world = new T.Scene(),
  models = new T.Group(),
  zones = new T.Group(),
  pins = new T.Group();
world.background = new T.Color('#30373c');
const renderer = new T.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
const canvas = renderer.domElement;
viewport.append(canvas);
renderer.setPixelRatio(Math.min(devicePixelRatio, 1.65));
const ortho = new T.OrthographicCamera(-160, 160, 100, -100, 0.1, 5000);
const perspective = new T.PerspectiveCamera(48, 1, 0.04, 6000);
let camera = perspective;
const orbit = new OrbitControls(camera, canvas);
orbit.mouseButtons.MIDDLE = T.MOUSE.ROTATE;
orbit.minDistance = 0.25;
orbit.maxDistance = 4000;
orbit.screenSpacePanning = false;
orbit.minZoom = 0.025;
orbit.maxZoom = 200;
const gizmo = new TransformControls(camera, canvas);
gizmo.setSize(0.72);
const outline = new T.Box3Helper(new T.Box3(), 0xd0fb77);
outline.material.depthTest = false;
outline.renderOrder = 8;
outline.visible = false;
const key = new T.DirectionalLight(0xfff1d4, 2.34);
key.position.set(-110, 180, -85);
key.castShadow = true;
Object.assign(key.shadow.camera, { left: -215, right: 215, top: 210, bottom: -210, near: 0.1, far: 580 });
key.shadow.camera.updateProjectionMatrix();
key.shadow.mapSize.set(2048, 2048);
key.shadow.normalBias = 0.09;
key.shadow.bias = -0.00014;
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = T.PCFSoftShadowMap;
renderer.shadowMap.autoUpdate = false;
const grid = new T.GridHelper(700, 70, 0xcfe4a4, 0xabb7c4);
grid.position.y = 0.72;
grid.material.transparent = true;
grid.material.opacity = 0.29;
grid.visible = false;
world.add(
  models,
  zones,
  pins,
  grid,
  gizmo.getHelper(),
  outline,
  key,
  new T.HemisphereLight(0xe9f4ff, 0xc1ac92, 1.72),
);
let redraw = true,
  active = null,
  tab = 'assets',
  mode = 'select',
  showZones = false,
  snap = false,
  doc;
const sources = new Map(),
  opened = new Set(),
  undo = [],
  redo = [];
let refs = new Map(),
  objects = new Map();
const invalidate = (shadows = false) => {
  redraw = true;
  if (shadows) {
    const sun = mapSun(models);
    if (sun && sun.y > 0) key.position.copy(sun).multiplyScalar(230);
    else key.position.set(-110, 180, -85);
    const factor = doc?.mapScale ?? 1;
    key.position.multiplyScalar(factor);
    const cam = key.shadow.camera;
    cam.right = 215 * factor;
    cam.left = -cam.right;
    cam.top = 210 * factor;
    cam.bottom = -cam.top;
    cam.far = 580 * factor;
    cam.updateProjectionMatrix();
    renderer.shadowMap.needsUpdate = true;
  }
};
const fly = flyControls(canvas, perspective, invalidate);
const above = new T.Vector3(0, 1, 0.000001).normalize();
const initialDirection = new T.Vector3(0.15, 0.97, 1).normalize();
const direction = initialDirection.clone();
let isPlanning = false;
function viewInfo() {
  const three = camera === perspective;
  $('top').setAttribute('aria-pressed', String(!three));
  $('perspective').setAttribute('aria-pressed', String(three));
  $('fly').setAttribute('aria-pressed', String(fly.active));
  $('viewlabel').textContent = fly.active
    ? 'FLY   /   ESC TO RETURN'
    : three
      ? 'PERSPECTIVE   /   ' + orbit.getDistance().toFixed(1) + ' cm'
      : 'TOP   /   ' + Math.round(camera.zoom * 100) + '%';
  $('hints').textContent = fly.active
    ? 'Drag to look   ·   WASD move   ·   Q / E down / up   ·   Shift faster   ·   Esc exit'
    : (three ? (isPlanning ? 'Middle drag to orbit' : 'Drag to orbit') : 'Top view') +
      '   ·   Right drag to pan   ·   Wheel to zoom';
  invalidate();
}
function setFly(on) {
  if (on === fly.active || isPlanning || gizmo.dragging) return;
  if (on) {
    switchView(perspective);
    gizmo.detach();
    orbit.enabled = false;
  } else {
    const reach = T.MathUtils.clamp(orbit.getDistance(), 2, 140);
    camera.getWorldDirection(orbit.target).multiplyScalar(reach).add(camera.position);
    orbit.enabled = true;
    orbit.update();
  }
  fly.set(on);
  if (!on) tool(mode);
  document.body.classList.toggle('flying', on);
  viewInfo();
}
function loop() {
  requestAnimationFrame(loop);
  fly.step();
  if (redraw) {
    renderer.render(world, camera);
    redraw = false;
  }
}
loop();
function resize() {
  const w = viewport.clientWidth,
    h = viewport.clientHeight;
  if (!w || !h) return;
  const span = Math.max(346, (210 * w) / h);
  Object.assign(ortho, {
    left: -span / 2,
    right: span / 2,
    top: (span * h) / w / 2,
    bottom: (-span * h) / w / 2,
  });
  ortho.updateProjectionMatrix();
  perspective.aspect = w / h;
  perspective.updateProjectionMatrix();
  renderer.setSize(w, h);
  invalidate();
}
new ResizeObserver(resize).observe(viewport);
resize();
function switchView(next) {
  if (fly.active) setFly(false);
  if (gizmo.dragging) return;
  const height = frustumHeight(camera, orbit.getDistance());
  if (camera === perspective) direction.subVectors(camera.position, orbit.target).normalize();
  camera = next;
  orbit.object = camera;
  gizmo.camera = camera;
  orbit.enableRotate = camera === perspective;
  orbit.maxPolarAngle = isPlanning ? Math.PI * 0.46 : Math.PI * 0.98;
  if (isPlanning) orbit.target.y = 0;
  setFraming(camera, orbit, camera === perspective ? direction : above, height);
  viewInfo();
}
function frame() {
  setFly(false);
  orbit.target.set(0, 0, 0);
  direction.copy(initialDirection);
  const height = Math.max(202, 402 / perspective.aspect);
  setFraming(
    camera,
    orbit,
    camera === perspective ? direction : above,
    (camera === perspective ? height : ortho.top * 2) * (doc?.mapScale ?? 1),
  );
  viewInfo();
}
frame();
orbit.addEventListener('change', viewInfo);
function focus() {
  setFly(false);
  const box = active ? new T.Box3().setFromObject(active) : new T.Box3().setFromObject(models);
  if (box.isEmpty()) return;
  const shift = camera.position.clone().sub(orbit.target).normalize();
  box.getCenter(orbit.target);
  setFraming(camera, orbit, shift, requiredHeight(camera, box, perspective.aspect));
  viewInfo();
}
const clean = (s) => s.replaceAll('_', ' ').replace(/\s+/g, ' ').trim();
async function source(a, data, force = false) {
  if (sources.has(a.file) && !force) return;
  const file = data ?? (await api.read(a.file, force));
  const buf = file.data.buffer;
  let root;
  if (file.ext === 'mesh') {
    root = new T.Group();
    root.add(readMesh(buf));
  } else {
    const gltf = await new GLTFLoader().parseAsync(buf, '');
    root = gltf.scene;
  }
  root.name = 'Source geometry';
  const wrapper = new T.Group();
  wrapper.name = file.name;
  wrapper.add(root);
  root.scale.multiplyScalar(file.scale);
  root.traverse((o) => {
    if (o !== root) o.name = clean(o.userData.name || o.name || 'Mesh');
    if (o.isMesh) {
      o.castShadow = true;
      o.receiveShadow = true;
      if (o.material.vertexColors && o.geometry.getAttribute('color')?.itemSize === 4)
        o.material.transparent = false;
    }
  });
  sources.set(a.file, wrapper);
}
function state(o) {
  return {
    name: o.name,
    p: o.position.toArray(),
    r: o.rotation.toArray().slice(0, 3),
    s: o.scale.toArray(),
    hidden: !o.visible,
    ...(o.userData.paint ? { paint: o.userData.paint } : {}),
  };
}
function apply(o, v) {
  if (!v) return;
  o.name = v.name;
  o.position.fromArray(v.p);
  o.rotation.set(...v.r);
  o.scale.fromArray(v.s);
  o.visible = !v.hidden;
  if (v.paint) paint(o, v.paint);
}
function paint(o, p) {
  o.userData.paint = p;
  o.traverse((child) => {
    if (!child.isMesh || Array.isArray(child.material)) return;
    if (!child.userData.unique) {
      child.material = child.material.clone();
      child.userData.unique = true;
    }
    child.material.color.set(p.color);
    child.material.roughness = p.rough;
    child.material.metalness = p.metal;
  });
}
const unitBox = new T.BoxGeometry(),
  unitCylinder = new T.CylinderGeometry(0.5, 0.5, 1, 36);
const zoneMat = new T.MeshBasicMaterial({
  color: 0xff8261,
  depthTest: false,
  depthWrite: false,
  opacity: 0.32,
  transparent: true,
});
const pinMat = new T.MeshBasicMaterial({ color: 0xcdfb69, depthTest: false, transparent: true });
let brickPrototype;
function mount() {
  gizmo.detach();
  active = null;
  outline.visible = false;
  models.clear();
  zones.clear();
  pins.clear();
  objects.clear();
  refs.clear();
  doc.assets.forEach((a, i) => {
    a.edits ??= {};
    a.copies ??= [];
    const original = sources.get(a.file).clone(true);
    const add = (o, id) => {
      refs.set(o, { a, id, key: i + '/' + id });
      objects.set(i + '/' + id, o);
      apply(o, a.edits[id]);
      const used = new Map();
      o.children.forEach((child, j) => {
        const label = child.name ? encodeURIComponent(child.name) : String(j);
        const count = used.get(label) ?? 0;
        used.set(label, count + 1);
        add(child, id + '.' + (id === '0' ? '0' : label + '~' + count));
      });
    };
    models.add(original);
    add(original, '0');
    for (const c of a.copies) {
      const base = objects.get(i + '/' + c.from);
      if (!base) continue;
      const copy = base.clone(true);
      copy.traverse((o) => delete o.userData.unique);
      original.add(copy);
      add(copy, c.id);
    }
  });
  let resourceIndex = 0;
  for (const [list, parent, pin] of [
    [doc.blocks, zones, false],
    [doc.markers, pins, true],
  ]) {
    list.forEach((v, i) => {
      const resource = pin && v.type === 'pile';
      const o = resource
        ? brickPrototype.clone()
        : new T.Mesh(pin || v.shape === 'circle' ? unitCylinder : unitBox, pin ? pinMat : zoneMat);
      o.name = v.name;
      o.position.set(v.x, resource ? 0 : pin ? 4 : 1.4, v.z);
      if (!resource) o.renderOrder = pin ? 6 : 5;
      if (resource) {
        // Match the initial draw in effects.rs. Only the marker goes into the navigation section.
        o.scale.setScalar(1.05);
        o.rotation.y = resourceIndex++ * 2.1;
      } else if (pin) o.scale.set(2, 8, 2);
      else {
        o.scale.set(v.width, 2.8, v.depth);
        o.rotation.y = v.angle;
      }
      const key = (pin ? 'p' : 'b') + i;
      refs.set(o, { v, pin, key });
      objects.set(key, o);
      parent.add(o);
    });
  }
  $('title').value = doc.name;
  refresh();
  invalidate(true);
}
function commit(o) {
  const info = refs.get(o);
  if (info.v) {
    const v = info.v;
    v.name = o.name;
    v.x = o.position.x;
    v.z = o.position.z;
    if (!info.pin) {
      v.width = Math.max(0.1, Math.abs(o.scale.x));
      v.depth = v.shape === 'circle' ? v.width : Math.max(0.1, Math.abs(o.scale.z));
      v.angle = o.rotation.y;
      o.scale.set(v.width, 2.8, v.depth);
    }
  } else info.a.edits[info.id] = state(o);
  invalidate(true);
}
function remember() {
  undo.push(JSON.stringify(doc));
  if (undo.length > 75) undo.shift();
  redo.length = 0;
  dirty();
}
function dirty(value = true) {
  api.dirty(value);
  document.title = (value ? '* ' : '') + doc.name + ' — Battalion Workshop';
}
function history(from, to) {
  if (!from.length) return;
  const id = refs.get(active)?.key;
  to.push(JSON.stringify(doc));
  doc = JSON.parse(from.pop());
  mount();
  choose(objects.get(id));
  dirty();
  if (plan.active()) plan.select(null);
}
async function open(action) {
  const next = await api.open(action);
  if (!next) return;
  for (const a of next.assets) await source(a);
  if (plan.active()) planning(false);
  doc = next;
  doc.areas ??= [];
  undo.length = redo.length = 0;
  opened.clear();
  opened.add('0/0');
  opened.add('0/0.0');
  tab = 'assets';
  showZones = false;
  $('filter').value = '';
  mount();
  frame();
  dirty(false);
  status('Project loaded  /  ' + doc.name);
}
function stats(o) {
  let tris = 0,
    meshes = 0,
    textures = 0;
  o.traverseVisible((n) => {
    if (n.isMesh) {
      meshes++;
      tris += (n.geometry.index?.count ?? n.geometry.attributes.position.count) / 3;
      if (n.material.map) textures++;
    }
  });
  return { meshes, tris, textures };
}
function statsHTML(data) {
  return data.map(([k, v]) => '<div class="stat">' + k + '<strong>' + v + '</strong></div>').join('');
}
function refresh() {
  const { W, H } = navigationGrid(doc.mapScale);
  const s = stats(models);
  $('numbers').innerHTML = statsHTML([
    ['Play area', 2 * W + ' × ' + 2 * H + ' cm'],
    ['Meshes', s.meshes.toLocaleString()],
    ['Triangles', s.tris.toLocaleString()],
    ['Blockers', doc.blocks.length + ' / 512'],
  ]);
  if (s.textures) status('Image textures preview only. Bake colors into vertices before engine export.');
  zones.visible = tab === 'collision' || showZones;
  pins.visible = !isPlanning;
  for (const pin of pins.children)
    pin.visible = refs.get(pin).v.type === 'pile' || tab === 'markers' || showZones;
  $('overlays').classList.toggle('on', showZones);
  for (const id of ['assets', 'collision', 'markers']) $(id).classList.toggle('on', id === tab);
  tree();
  inspect();
  invalidate();
}
function tree() {
  const host = $('tree');
  host.replaceChildren();
  const query = $('filter').value.toLowerCase();
  function row(o, depth, group = null) {
    const meta = refs.get(o),
      id = group?.key ?? meta.key;
    const name = group?.name ?? o.name;
    const kids = group?.items ?? o.children;
    const expanded = opened.has(id);
    const r = el(
      'div',
      'row' +
        (o && o === active ? ' sel' : '') +
        (group || !depth ? ' head' : '') +
        (o && !o.visible ? ' dim' : ''),
    );
    r.style.paddingLeft = 6 + depth * 13 + 'px';
    r.title = name;
    const toggle = () => {
      expanded ? opened.delete(id) : opened.add(id);
      tree();
    };
    if (kids.length && !query) {
      const b = el('button');
      b.innerHTML = icon(expanded ? 'chevron-down' : 'chevron-right');
      b.onclick = (e) => {
        e.stopPropagation();
        toggle();
      };
      r.append(b);
    }
    const type = group
      ? 'folder'
      : meta.pin
        ? 'map-pin'
        : meta.v
          ? meta.v.shape === 'rect'
            ? 'square'
            : 'circle'
          : o.isMesh
            ? 'box'
            : 'boxes';
    const glyph = el('div');
    glyph.innerHTML = icon(type);
    glyph.style.display = 'flex';
    r.append(glyph, el('span', '', name));
    if (group) r.append(el('small', '', kids.length));
    if (o && !meta.v) {
      const eye = el('button');
      eye.title = 'Include in viewport and export';
      eye.innerHTML = icon(o.visible ? 'eye' : 'eye-off');
      eye.onclick = (e) => {
        e.stopPropagation();
        remember();
        o.visible = !o.visible;
        commit(o);
        refresh();
      };
      r.append(eye);
    }
    r.onclick = () => (group ? toggle() : choose(o));
    r.ondblclick = () => {
      if (o) focus();
    };
    host.append(r);
    if (expanded && !query) {
      const grouped = new Map();
      for (const child of kids) {
        const name = group ? null : child.userData.layer;
        if (!name) {
          row(child, depth + 1);
          continue;
        }
        if (!grouped.has(name)) grouped.set(name, []);
        grouped.get(name).push(child);
      }
      for (const [name, items] of [...grouped].sort(([a], [b]) => a.localeCompare(b)))
        row(null, depth + 1, { name: name.split('/').pop().trim(), items, key: id + name });
    }
  }
  const parent = tab === 'assets' ? models : tab === 'collision' ? zones : pins;
  if (query)
    parent.traverse((o) => {
      if (o !== parent && o.name.toLowerCase().includes(query)) row(o, 0);
    });
  else parent.children.forEach((o) => row(o, 0));
  if (!host.children.length)
    host.append(
      el(
        'p',
        'note',
        query
          ? 'No matching objects.'
          : tab === 'assets'
            ? 'Import a Blender scene, glTF model or engine mesh.'
            : 'Add a shape or pin below.',
      ),
    );
  icons();
}
function tool(next) {
  mode = next;
  gizmo.detach();
  for (const id of ['select', 'translate', 'rotate', 'scale']) $(id).classList.toggle('on', id === mode);
  const info = refs.get(active);
  if (!fly.active && active && mode !== 'select' && (!info.pin || mode === 'translate')) {
    gizmo.setMode(mode);
    gizmo.attach(active);
    gizmo.showX = !info.v || mode !== 'rotate';
    gizmo.showY = !info.v || mode === 'rotate';
    gizmo.showZ = !info.v || (mode !== 'rotate' && active.geometry !== unitCylinder);
  }
  invalidate();
}
function highlight() {
  outline.visible = !!active && active.visible;
  if (outline.visible) outline.box.setFromObject(active);
  invalidate();
}
function choose(o) {
  active = o ?? null;
  if (active) {
    const m = refs.get(o);
    tab = m.pin ? 'markers' : m.v ? 'collision' : 'assets';
    for (let n = o.parent; refs.has(n); n = n.parent) {
      const key = refs.get(n).key;
      opened.add(key);
      if (n.userData.layer) opened.add(refs.get(n.parent)?.key + n.userData.layer);
    }
    if (o.userData.layer) opened.add(refs.get(o.parent)?.key + o.userData.layer);
  }
  tool(mode);
  highlight();
  refresh();
  document.querySelector('.row.sel')?.scrollIntoView({ block: 'nearest' });
}
function edit(fn) {
  if (!active) return;
  remember();
  fn(active);
  commit(active);
  highlight();
  refresh();
}
function inspect() {
  const panel = $('props');
  panel.replaceChildren();
  function part(title) {
    const p = el('div', 'part');
    p.append(el('h3', '', title));
    panel.append(p);
    return p;
  }
  function buttons(parent, items) {
    const row = el('div', 'buttons');
    for (const [name, fn] of items) {
      const b = el('button', '', name);
      b.onclick = fn;
      row.append(b);
    }
    parent.append(row);
  }
  function note(s) {
    panel.append(el('div', 'note', s));
  }
  if (!active) {
    const p = part('Environment');
    p.innerHTML += statsHTML([
      ['Coordinate system', 'Y up'],
      ['Scale', '1 unit = 1 cm'],
      ['Source files', doc.assets.length],
    ]);
    note('Select scenery in the viewport or expand a layer to edit individual models.');
    const tools = part('Placement');
    buttons(tools, [
      ['Box blocker', () => add('rect')],
      ['Circle', () => add('circle')],
    ]);
    buttons(tools, [['Add reference pin', () => add('pin')]]);
    note(
      'Use Navigation & spawns to draw paths, set danger costs and place headquarters. Simple reference pins stay in the editor.',
    );
    const exp = part('Engine output');
    note('Map export includes visible meshes and all blockers. Select a model to export a standalone mesh.');
    return;
  }
  const o = active,
    m = refs.get(o),
    name = el('input');
  name.value = o.name;
  name.onchange = () => edit((o) => (o.name = name.value.trim() || o.name));
  panel.append(name);
  function inputs(parent, label, arr, update, labs = ['X', 'Y', 'Z']) {
    parent.append(el('h4', '', label));
    const row = el('div', 'triple');
    parent.append(row);
    arr.forEach((v, i) => {
      const field = el('label', '', labs[i]),
        n = el('input');
      n.type = 'number';
      n.step = 'any';
      n.value = +v.toFixed(4);
      n.onchange = () => {
        if (n.value !== '' && Number.isFinite(+n.value)) edit(() => update(i, +n.value));
      };
      field.append(n);
      row.append(field);
    });
  }
  const p = part('Transform');
  if (m.v) {
    if (m.pin && m.v.type) note('Match marker. Use Navigation & spawns to validate placement.');
    inputs(p, 'Center · cm', [o.position.x, o.position.z], (i, v) => (o.position[i ? 'z' : 'x'] = v), ['X', 'Z']);
    if (!m.pin) {
      const circle = m.v.shape === 'circle';
      inputs(
        p,
        circle ? 'Diameter · cm' : 'Size · cm',
        circle ? [o.scale.x] : [o.scale.x, o.scale.z],
        (i, v) => (o.scale[i ? 'z' : 'x'] = Math.max(0.1, v)),
        ['X', 'Z'],
      );
      if (!circle)
        inputs(
          p,
          'Heading · deg',
          [T.MathUtils.radToDeg(o.rotation.y)],
          (_, v) => (o.rotation.y = T.MathUtils.degToRad(v)),
          ['Y'],
        );
    }
    buttons(p, [
      ['Duplicate', duplicate],
      ['Remove', remove],
    ]);
    return;
  }
  inputs(p, 'Local position · cm', o.position.toArray(), (i, v) => o.position.setComponent(i, v));
  inputs(
    p,
    'Rotation · deg',
    o.rotation.toArray().slice(0, 3).map(T.MathUtils.radToDeg),
    (i, v) => (o.rotation['xyz'[i]] = T.MathUtils.degToRad(v)),
  );
  inputs(p, 'Scale', o.scale.toArray(), (i, v) => o.scale.setComponent(i, v || 0.001));
  const box = new T.Box3().setFromObject(o),
    size = box.getSize(new T.Vector3());
  buttons(p, [
    [
      'Ground',
      () =>
        edit(() => {
          const v = o.getWorldPosition(new T.Vector3());
          v.y -= box.min.y;
          o.position.copy(o.parent.worldToLocal(v));
        }),
    ],
    ['Duplicate', duplicate],
    ['Remove', remove],
  ]);
  const prop = part('Geometry');
  prop.innerHTML += statsHTML([
    [
      'Bounds · cm',
      size
        .toArray()
        .map((x) => +x.toFixed(1))
        .join(' × '),
    ],
    ['Triangles', stats(o).tris.toLocaleString()],
  ]);
  buttons(prop, [
    ['Fit blocker', () => add('rect', box)],
    ['Export mesh', () => publish('mesh')],
  ]);
  const mat = part('Material override'),
    tint = el('input');
  tint.type = 'color';
  const paintData = o.userData.paint ?? {
    color: '#' + (o.material?.color?.getHexString() ?? 'ffffff'),
    rough: o.material?.roughness ?? 0.55,
    metal: o.material?.metalness ?? 0,
  };
  tint.value = paintData.color;
  tint.onchange = () => edit(() => paint(o, { ...paintData, color: tint.value }));
  mat.append(tint);
  inputs(
    mat,
    'Roughness / metallic',
    [paintData.rough, paintData.metal],
    (i, v) => paint(o, { ...paintData, [i ? 'metal' : 'rough']: T.MathUtils.clamp(v, 0, 1) }),
    ['R', 'M'],
  );
  buttons(mat, [
    [
      'Reset source defaults',
      () => {
        remember();
        delete m.a.edits[m.id];
        mount();
        choose(objects.get(m.key));
      },
    ],
  ]);
  note(m.a.file);
}
function add(shape, box) {
  remember();
  const pos = box ? box.getCenter(new T.Vector3()) : orbit.target,
    size = box ? box.getSize(new T.Vector3()) : new T.Vector3(12, 1, 8);
  const pin = shape === 'pin',
    list = pin ? doc.markers : doc.blocks;
  list.push({
    name: (pin ? 'Reference' : shape === 'rect' ? 'Box' : 'Circle') + ' ' + (list.length + 1),
    x: pos.x,
    z: pos.z,
    ...(pin
      ? {}
      : {
          shape,
          width: Math.max(0.2, size.x),
          depth: Math.max(0.2, shape === 'circle' ? size.x : size.z),
          angle: 0,
        }),
  });
  $('filter').value = '';
  mount();
  choose(objects.get((pin ? 'p' : 'b') + (list.length - 1)));
  tool('translate');
}
function duplicate() {
  if (!active) return;
  const m = refs.get(active);
  remember();
  let id;
  if (m.v) {
    const list = m.pin ? doc.markers : doc.blocks;
    list.push({ ...m.v, x: m.v.x + 5, name: m.v.name + ' copy' });
    id = (m.pin ? 'p' : 'b') + (list.length - 1);
    if (['green', 'tan'].includes(m.v.type)) delete list.at(-1).type;
  } else if (m.id === '0') {
    const a = structuredClone(m.a);
    doc.assets.push(a);
    id = doc.assets.length - 1 + '/0';
    const s = state(active);
    s.p[0] += 5;
    s.name += ' copy';
    a.edits['0'] = s;
  } else {
    const key = 'd' + m.a.copies.length;
    const local = models.children[doc.assets.indexOf(m.a)].matrixWorld
      .clone()
      .invert()
      .multiply(active.matrixWorld);
    const tmp = new T.Object3D();
    local.decompose(tmp.position, tmp.quaternion, tmp.scale);
    tmp.position.x += 5;
    tmp.name = active.name + ' copy';
    m.a.copies.push({ id: key, from: m.id });
    m.a.edits[key] = state(tmp);
    id = doc.assets.indexOf(m.a) + '/' + key;
  }
  mount();
  choose(objects.get(id));
  tool('translate');
}
function remove() {
  if (!active) return;
  const m = refs.get(active);
  remember();
  if (m.v) {
    const a = m.pin ? doc.markers : doc.blocks;
    a.splice(a.indexOf(m.v), 1);
  } else if (m.id === '0') doc.assets.splice(doc.assets.indexOf(m.a), 1);
  else {
    active.visible = false;
    commit(active);
    status('Excluded from export. Use the eye icon to restore.');
  }
  mount();
}
const plan = planner({
  world,
  canvas,
  orbit,
  invalidate,
  documentData: () => doc,
  remember,
  status,
  changed: () => {
    mount();
    choose(null);
  },
});
function planning(on) {
  setFly(false);
  isPlanning = on;
  document.body.classList.toggle('planning', on);
  if (on) {
    tool('select');
    tab = 'assets';
    showZones = false;
    choose(null);
  }
  plan.enable(on);
  switchView(camera);
  invalidate(true);
}
click('navigation', () => planning(!plan.active()));
async function publish(kind) {
  await task(kind === 'play' ? 'Building local playtest' : 'Packing engine geometry', async () => {
    if (kind === 'mesh' && (!active || refs.get(active).v)) throw Error('Select a model first.');
    const target = kind === 'mesh' ? active : models;
    const nav = kind === 'mesh' ? null : bake(doc);
    if (nav?.errors.length) {
      planning(true);
      throw Error(nav.errors.join('\n'));
    }
    let output = target;
    if (kind === 'mesh') {
      target.updateWorldMatrix(true, true);
      output = target.clone(true);
      output.matrixAutoUpdate = false;
      output.matrix.copy(target.matrixWorld);
      output.matrix.setPosition(0, 0, 0);
    }
    const chunks = compile(output);
    if (kind === 'mesh' && chunks.length !== 1)
      throw Error('A standalone mesh is limited to 65,535 vertices. Select a smaller part or export a map.');
    const dest = await api.publish(kind, kind === 'mesh' ? chunks[0] : pack(chunks, nav.blocks, nav, mapSun(models)));
    if (dest) status((kind === 'play' ? 'Launched local match' : 'Exported') + '  /  ' + dest);
  });
}
for (const mode of ['select', 'translate', 'rotate', 'scale']) click(mode, () => tool(mode));
for (const id of ['assets', 'collision', 'markers'])
  click(id, () => {
    tab = id;
    $('filter').value = '';
    choose(null);
  });
for (const id of ['sample', 'open', 'new']) click(id, () => task('Opening project', () => open(id)));
for (const id of ['save', 'saveAs'])
  click(id, () =>
    task('Saving project', async () => {
      const path = await api.save(doc, id === 'saveAs');
      if (path) {
        dirty(false);
        status('Saved  /  ' + path);
      }
    }),
  );
click('import', () =>
  task('Importing asset through glTF', async () => {
    if (plan.active()) planning(false);
    const data = await api.import();
    if (!data) return;
    const a = { file: data.file, edits: {}, copies: [] };
    await source(a, data, true);
    remember();
    doc.assets.push(a);
    mount();
    choose(models.children.at(-1));
    focus();
    status('Imported  /  ' + data.name);
  }),
);
click('reload', () =>
  task('Refreshing source files', async () => {
    if (plan.active()) planning(false);
    const a = refs.get(active)?.a;
    for (const file of a ? [a] : doc.assets) await source(file, null, true);
    mount();
    status('Refreshed from disk');
  }),
);
click('undo', () => history(undo, redo));
click('redo', () => history(redo, undo));
click('export', () => publish('map'));
click('play', () => publish('play'));
for (const s of ['rect', 'circle', 'marker']) click(s, () => add(s === 'marker' ? 'pin' : s));
click('focus', focus);
click('home', () => frame());
click('top', () => switchView(ortho));
click('perspective', () => switchView(perspective));
click('fly', () => setFly(!fly.active));
click('grid', () => {
  $('grid').classList.toggle('on', (grid.visible = !grid.visible));
  invalidate();
});
click('snap', () => {
  $('snap').classList.toggle('on', (snap = !snap));
  gizmo.setTranslationSnap(snap ? 1 : null);
  gizmo.setRotationSnap(snap ? Math.PI / 12 : null);
  gizmo.setScaleSnap(snap ? 0.1 : null);
});
click('overlays', () => {
  showZones = !showZones;
  if (!showZones && tab !== 'assets') {
    tab = 'assets';
    choose(null);
  }
  refresh();
});
$('filter').oninput = tree;
$('title').onchange = () => {
  remember();
  doc.name = $('title').value;
  dirty();
};
gizmo.addEventListener('dragging-changed', (e) => {
  orbit.enabled = !e.value;
  if (e.value) remember();
  else if (active) {
    commit(active);
    refresh();
  }
});
gizmo.addEventListener('change', () => {
  highlight();
  invalidate(true);
});
let down;
canvas.addEventListener('pointerdown', (e) => {
  down = [e.clientX, e.clientY, gizmo.dragging || (!!gizmo.axis && gizmo.enabled && !!gizmo.object)];
});
canvas.addEventListener('pointerup', (e) => {
  if (!down || e.button !== 0 || down[2] || Math.hypot(down[0] - e.clientX, down[1] - e.clientY) > 4 || working)
    return;
  const r = canvas.getBoundingClientRect(),
    ray = new T.Raycaster();
  ray.setFromCamera(
    new T.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2),
    camera,
  );
  function hit(parent) {
    return ray.intersectObject(parent).find(({ object }) => {
      for (let o = object; o; o = o.parent) if (!o.visible) return false;
      return refs.has(object);
    })?.object;
  }
  let o = (pins.visible && hit(pins)) || (zones.visible && hit(zones)) || hit(models);
  if (!e.altKey && o && refs.get(o)?.a) {
    while (o.parent?.isGroup && !o.parent.userData.layer && o.parent.parent?.userData.layer) o = o.parent;
    if (o.parent?.userData.layer) o = o.parent;
  }
  choose(o);
});
window.addEventListener('keydown', (e) => {
  if (working || e.target.tagName === 'INPUT') return;
  const k = e.key.toLowerCase();
  if (!e.ctrlKey && e.shiftKey && k === 'f' && !isPlanning) {
    if (!e.repeat) setFly(!fly.active);
    return;
  }
  if (fly.active && !e.ctrlKey) {
    if (k === 'escape') setFly(false);
    else if (k === 'home') frame();
    else if (k === '2' || k === 't') switchView(ortho);
    return;
  }
  if (!e.ctrlKey && ['2', '3', 't', 'home'].includes(k)) {
    $(k === 'home' ? 'home' : k === '3' ? 'perspective' : 'top').click();
    return;
  }
  if (plan.active() && !e.ctrlKey) {
    plan.key(k);
    return;
  }
  if (e.ctrlKey && k === 'd') {
    e.preventDefault();
    duplicate();
    return;
  }
  if (k === 'delete') {
    remove();
    return;
  }
  if (k === 'escape') {
    choose(null);
    return;
  }
  const id = (
    e.ctrlKey
      ? { s: e.shiftKey ? 'saveAs' : 'save', z: 'undo', y: 'redo', o: 'open' }
      : { q: 'select', w: 'translate', e: 'rotate', r: 'scale', t: 'top', home: 'home', f: 'focus', c: 'overlays' }
  )[k];
  if (id) {
    e.preventDefault();
    $(id).click();
  }
});
icons();
const { smoke, navigation } = await api.ready();
try {
  brickPrototype = readMesh((await api.bricks()).buffer);
  brickPrototype.castShadow = brickPrototype.receiveShadow = true;
  await open('sample');
  $('busy').hidden = true;
  if (navigation) planning(true);
  if (smoke) {
    const yardSun = mapSun(models);
    if (!yardSun || yardSun.y <= 0) throw Error('Hosepipe Hollow lost its Blender Sun');
    const previews = pins.children.filter((o) => o.geometry === brickPrototype.geometry && o.visible);
    if (previews.length !== doc.markers.filter((m) => m.type === 'pile').length)
      throw Error('Missing resource previews');
    const initialHQ = doc.markers.find((m) => m.type === 'green').x;
    const editedHQ = initialHQ === -121 ? -118 : -121 * (doc.mapScale ?? 1);
    if (camera !== perspective) throw Error('Expected perspective at startup');
    const baseObject = [...objects.values()].find((o) => o.isMesh && o.geometry.attributes.position.count < 3000);
    choose(baseObject);
    tool('translate');
    $('top').click();
    if (!camera.isOrthographicCamera || gizmo.camera !== camera || gizmo.object !== baseObject)
      throw Error('Top view lost selection');
    $('perspective').click();
    focus();
    if (!camera.isPerspectiveCamera || gizmo.camera !== camera || !Number.isFinite(orbit.getDistance()))
      throw Error('Perspective focus failed');
    $('fly').click();
    const start = camera.position.clone();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'w', code: 'KeyW' }));
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    window.dispatchEvent(new KeyboardEvent('keyup', { key: 'w', code: 'KeyW' }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    if (camera.position.distanceTo(start) < 0.01 || fly.active || !orbit.enabled || gizmo.object !== baseObject)
      throw Error('Fly movement failed');
    frame();
    choose(models.children[0]);
    add('rect');
    duplicate();
    remove();
    history(undo, redo);
    history(redo, undo);
    history(undo, redo);
    history(undo, redo);
    history(undo, redo);
    choose(null);
    tab = 'assets';
    tool('select');
    refresh();
    planning(true);
    const nav = bake(doc),
      chunks = compile(models),
      data = pack(chunks, nav.blocks, nav, mapSun(models));
    const before = doc.areas.length;
    function tap(x, z) {
      const pt = new T.Vector3(x, 0, z).project(camera),
        r = canvas.getBoundingClientRect();
      const event = {
        button: 0,
        pointerId: 1,
        clientX: r.left + ((pt.x + 1) * r.width) / 2,
        clientY: r.top + ((1 - pt.y) * r.height) / 2,
      };
      canvas.dispatchEvent(new PointerEvent('pointerdown', event));
      canvas.dispatchEvent(new PointerEvent('pointerup', event));
    }
    canvas.setPointerCapture = () => {};
    canvas.releasePointerCapture = () => {};
    const heading = orbit.getAzimuthalAngle();
    for (const [event, clientX] of [
      ['pointerdown', 400],
      ['pointermove', 455],
      ['pointerup', 455],
    ]) {
      canvas.dispatchEvent(
        new PointerEvent(event, {
          button: 1,
          buttons: event === 'pointerup' ? 0 : 4,
          pointerId: 2,
          clientX,
          clientY: 400,
        }),
      );
    }
    camera.updateMatrixWorld();
    if (Math.abs(heading - orbit.getAzimuthalAngle()) < 0.01) throw Error('Planner did not orbit');
    $('navtools').children[2].click();
    tap(-34, -20);
    $('top').click();
    tap(-20, -20);
    $('perspective').click();
    tap(-25, -32);
    plan.key('enter');
    if (
      doc.areas.length !== before + 1 ||
      JSON.stringify(doc.areas.at(-1).points) !== '[[-34,-20],[-20,-20],[-25,-32]]'
    )
      throw Error('Polygon drawing failed');
    $('navtools').children[3].click();
    tap(editedHQ, 0);
    await api.save(doc, true);
    await open('open');
    if (doc.markers.find((m) => m.type === 'green').x !== editedHQ || doc.areas.length !== before + 1)
      throw Error('Project round trip failed');
    const prop = [...objects.values()].find((o) => o.isMesh && o.geometry.attributes.position.count < 3000);
    const single = compile(prop)[0];
    readMesh(single);
    await api.publish('mesh', single);
    await open('sample');
    if (doc.markers.find((m) => m.type === 'green').x !== initialHQ || doc.areas.length !== before)
      throw Error('Reload failed');
    await api.publish('map', data);
    for (let i = 0; i < 5; i++) await new Promise((r) => requestAnimationFrame(r));
    await new Promise((r) => setTimeout(r, 600));
    await api.result({
      ...stats(models),
      chunks: chunks.length,
      blocks: nav.blocks.length,
      bytes: data.byteLength,
      roundtrip: true,
      perspective: true,
      fly: true,
      mixedViewPolygon: true,
      brickStacks: previews.length,
      sunDirection: yardSun.toArray(),
      grid: [nav.W, nav.H],
      routeCells: nav.route.length,
    });
  }
} catch (e) {
  $('busy').hidden = true;
  console.error(e);
  status(e.message);
  if (smoke) await api.result({ error: e.stack });
  else {
    doc = { version: 1, name: 'Untitled', assets: [], blocks: [], markers: [] };
    mount();
  }
}
