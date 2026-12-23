import * as T from 'three';
import { bake, contains, findPath, simple, kinds } from './nav.mjs';

const colours = {
  walk: '#6cedbd',
  cut: '#ff826b',
  danger: '#ffb542',
  green: '#aafa61',
  tan: '#ffbc80',
  pile: '#81cdff',
};
const titles = { ...kinds, green: 'Green HQ', tan: 'Tan HQ', pile: 'Plastic bricks' };
export function planner({ world, canvas, orbit, invalidate, documentData, remember, changed, status }) {
  const $ = (id) => document.getElementById(id);
  const ctx = document.createElement('canvas').getContext('2d');
  const s = 8;
  ctx.canvas.width = 300 * s;
  ctx.canvas.height = 180 * s;
  const map = new T.CanvasTexture(ctx.canvas);
  map.colorSpace = T.SRGBColorSpace;
  map.generateMipmaps = false;
  map.minFilter = T.LinearFilter;
  const overlay = new T.Mesh(
    new T.PlaneGeometry(300, 180),
    new T.MeshBasicMaterial({ map, transparent: true, depthWrite: false, depthTest: false }),
  );
  overlay.rotation.x = -Math.PI / 2;
  overlay.visible = false;
  overlay.renderOrder = 50;
  world.add(overlay);
  let selected = null,
    type = '',
    draft = [],
    cursor = null,
    drag = null,
    nav = null,
    showGrid = true,
    showRoute = true;
  let probe = [],
    path = [],
    mesh = false;
  const d = () => documentData(),
    polys = () => d().areas,
    markers = () => d().markers.filter((p) => titles[p.type]);
  const el = (tag, text, cls = '') => {
    let e = document.createElement(tag);
    e.textContent = text;
    e.className = cls;
    return e;
  };
  function draw() {
    const { W, H, center } = nav;
    const scale = ctx.canvas.width / (2 * W);
    overlay.scale.set(W / 150, H / 90, 1);
    ctx.setTransform(scale, 0, 0, scale, ctx.canvas.width / 2, ctx.canvas.height / 2);
    ctx.clearRect(-W, -H, 2 * W, 2 * H);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    function line(pts, c, width, closed = false, alpha = '25') {
      if (!pts.length) return;
      ctx.beginPath();
      ctx.moveTo(...pts[0]);
      for (const p of pts.slice(1)) ctx.lineTo(...p);
      if (closed) {
        ctx.closePath();
        ctx.fillStyle = c + alpha;
        ctx.fill();
      }
      ctx.strokeStyle = c;
      ctx.lineWidth = width;
      ctx.stroke();
    }
    function dot(p, r, c) {
      ctx.beginPath();
      ctx.arc(...p, r, 0, Math.PI * 2);
      ctx.fillStyle = c;
      ctx.fill();
      ctx.strokeStyle = '#182322';
      ctx.lineWidth = 0.4;
      ctx.stroke();
    }
    if (showGrid || mesh) {
      for (let i = 0; i < nav.state.length; i++) {
        const [x, z] = center(i);
        ctx.fillStyle =
          nav.state[i] === 2
            ? '#170e16a6'
            : nav.danger[i]
              ? '#ff950e80'
              : nav.state[i]
                ? '#80bdd336'
                : '#3df9ce43';
        if (showGrid) ctx.fillRect(x - 0.96, z - 0.96, 1.92, 1.92);
        if (mesh && nav.state[i] !== 2) {
          ctx.strokeStyle = '#b0ffee96';
          ctx.lineWidth = 0.094;
          ctx.beginPath();
          ctx.moveTo(x - 1, z - 1);
          ctx.lineTo(x + 1, z - 1);
          ctx.lineTo(x + 1, z + 1);
          ctx.lineTo(x - 1, z + 1);
          ctx.closePath();
          ctx.lineTo(x + 1, z + 1);
          ctx.stroke();
        }
      }
    }
    ctx.strokeStyle = '#e8f3f6';
    ctx.lineWidth = 0.4;
    ctx.strokeRect(-W, -H, 2 * W, 2 * H);
    for (const a of polys()) {
      line(a.points, colours[a.type], a === selected ? 0.85 : 0.42, true, a === selected ? '60' : '1f');
      if (a === selected) for (const p of a.points) dot(p, 1.5, '#ffffff');
    }
    if (showRoute) {
      const pts = type === 'probe' ? path : nav.route;
      line(pts, '#122121', 1.48);
      line(pts, '#f9ffdc', 0.69);
      if (type === 'probe') for (const pt of probe) dot(pt, 1.9, '#fff');
    }
    for (const m of markers()) {
      const c = colours[m.type];
      if (m.type === 'pile') {
        dot([m.x, m.z], 5, '#17211e');
        ctx.save();
        ctx.translate(m.x, m.z);
        ctx.fillStyle = '#f24236';
        ctx.fillRect(-3.5, -3.5, 7, 3.4);
        ctx.fillStyle = '#227dff';
        ctx.fillRect(-3.5, 0.1, 3.4, 3.4);
        ctx.fillStyle = '#ffcb22';
        ctx.fillRect(0.1, 0.1, 3.4, 3.4);
        ctx.fillStyle = '#ffffffa0';
        for (let i = 0; i < 16; i++) {
          ctx.beginPath();
          ctx.arc(((i % 4) - 1.5) * 1.75, (Math.floor(i / 4) - 1.5) * 1.75, 0.5, 0, 2 * Math.PI);
          ctx.fill();
        }
        ctx.restore();
      } else {
        ctx.fillStyle = c;
        ctx.fillRect(m.x - 7, m.z - 7, 14, 14);
        ctx.strokeStyle = '#17211e';
        ctx.lineWidth = 0.8;
        ctx.strokeRect(m.x - 7, m.z - 7, 14, 14);
        ctx.fillStyle = '#152521';
        ctx.font = 'bold 3.6px Arial';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText('HQ', m.x, m.z);
      }
      if (selected === m) {
        ctx.strokeStyle = 'white';
        ctx.lineWidth = 0.7;
        ctx.strokeRect(m.x - 8, m.z - 8, 16, 16);
      }
    }
    if (draft.length) {
      line(cursor ? [...draft, cursor] : draft, colours[type], 0.73);
      for (const p of draft) dot(p, 1.17, colours[type]);
    }
    map.needsUpdate = true;
    invalidate();
  }
  function button(parent, name, fn, on = false) {
    const b = el('button', name, on ? 'on' : '');
    b.onclick = fn;
    parent.append(b);
    return b;
  }
  function start(tool) {
    probe = [];
    path = [];
    selected = null;
    type = tool;
    draft = [];
    cursor = null;
    canvas.style.cursor = type ? 'crosshair' : 'default';
    render();
  }
  function finish() {
    if (!simple(draft)) {
      status('Use at least 3 points and keep edges from crossing.');
      return;
    }
    remember();
    const a = { type, name: kinds[type] + ' ' + (polys().length + 1), points: draft, cost: 40 };
    polys().push(a);
    select(a);
  }
  function select(a) {
    type = '';
    draft = [];
    cursor = null;
    canvas.style.cursor = 'default';
    selected = a;
    render();
  }
  function remove() {
    if (!selected) return;
    remember();
    const list = selected.points ? polys() : d().markers;
    list.splice(list.indexOf(selected), 1);
    select(null);
  }
  function render() {
    nav = bake(d());
    draw();
    const tools = $('navtools'),
      tree = $('tree'),
      panel = $('props');
    tools.replaceChildren();
    tree.replaceChildren();
    panel.replaceChildren();
    for (const item of ['walk', 'cut', 'danger', 'green', 'tan', 'pile']) {
      const b = button(tools, titles[item], () => start(type === item ? '' : item), item === type);
      b.style.borderLeft = '3px solid ' + colours[item];
    }
    for (const [title, items] of [
      ['MATCH SETUP', markers()],
      ['NAVIGATION AREAS', polys()],
    ]) {
      tree.append(el('div', title, 'cap'));
      for (const a of items) {
        const r = el('div', '', 'row' + (a === selected ? ' sel' : ''));
        const flag = el('strong', '◆');
        flag.style.color = colours[a.type];
        r.append(flag, el('span', a.name));
        r.onclick = () => select(a);
        tree.append(r);
      }
    }
    const check = el('div', nav.errors[0] || 'Route connected', 'check' + (nav.errors.length ? ' warn' : ''));
    panel.append(check);
    const opts = el('div', '', 'buttons');
    panel.append(opts);
    button(
      opts,
      'Grid',
      () => {
        showGrid = !showGrid;
        render();
      },
      showGrid,
    );
    button(
      opts,
      'Route',
      () => {
        showRoute = !showRoute;
        render();
      },
      showRoute,
    );
    button(
      opts,
      'Mesh',
      () => {
        mesh = !mesh;
        render();
      },
      mesh,
    );
    const test = el('div', '', 'buttons');
    panel.append(test);
    button(
      test,
      'Test route between two points',
      () => {
        showRoute = true;
        start('probe');
      },
      type === 'probe',
    );
    const part = el('div', '', 'part');
    panel.append(part);
    part.append(el('h3', titles[type] || selected?.name || 'Navigation'));
    const note = (t) => part.append(el('p', t, 'note'));
    if (type === 'probe') {
      note(
        probe.length === 2
          ? path.length
            ? 'Path found · ' + path.length + ' cells. Click another start point.'
            : 'No path. Click to try another pair.'
          : probe.length
            ? 'Click a destination.'
            : 'Click a start point on the navigation surface.',
      );
      button(part, 'End route test', () => start(''));
    } else if (type) {
      note(
        kinds[type]
          ? 'Click vertices on the map. Finish with Enter or click the first vertex. Backspace removes a point. Esc cancels.'
          : 'Click the map to place ' + titles[type] + '. Drag the marker to adjust it.',
      );
      const row = el('div', '', 'buttons');
      part.append(row);
      if (kinds[type]) button(row, 'Finish area', finish);
      button(row, 'Cancel', () => start(''));
    } else if (selected) {
      const input = el('input', '');
      input.value = selected.name;
      part.append(input);
      input.onchange = () => {
        remember();
        selected.name = input.value || selected.name;
        render();
      };
      const numeric = (label, field, lo, hi) => {
        const n = el('input', '');
        n.type = 'number';
        n.min = lo;
        n.max = hi;
        n.value = selected[field];
        n.onchange = () => {
          remember();
          selected[field] = Math.min(hi, Math.max(lo, +n.value));
          render();
        };
        part.append(el('h4', label), n);
      };
      if (selected.type === 'danger') numeric('Added travel cost per cell', 'cost', 1, 255);
      if (selected.points)
        note(
          'Drag the white vertices to reshape this polygon. Double-click an edge to insert a vertex. Right-click a vertex to remove it.',
        );
      else {
        numeric('X · cm', 'x', -nav.W, nav.W);
        numeric('Z · cm', 'z', -nav.H, nav.H);
      }
      const row = el('div', '', 'buttons');
      part.append(row);
      button(row, 'Remove', remove);
    } else
      note(
        'Choose a tool on the left or select an existing area. Drag HQs and brick stacks directly. Right drag pans the view.',
      );
    note(
      'Teal areas combine to form the walkable surface. Red exclusions block movement. Orange danger zones increase travel cost without causing damage.',
    );
    note(
      'The white line previews a route between HQ centers before buildings spawn. A normal step costs 10 and a diagonal costs 14.',
    );
    $('numbers').replaceChildren();
    for (const [label, value] of [
      ['Routing grid', nav.W + " × " + nav.H],
      ['Cell size', '2 cm'],
      ['Baked blockers', nav.blocks.length + ' / 512'],
      ['Brick stacks', nav.piles.length],
    ]) {
      const row = el('div', label, 'stat');
      row.append(el('strong', value));
      $('numbers').append(row);
    }
    if (nav.errors.length) status(nav.errors.join('  /  '));
    else status('Navigation preview  /  ' + nav.route.length + ' route cells');
  }
  const ray = new T.Raycaster(),
    plane = new T.Plane(new T.Vector3(0, 1, 0), 0);
  function pos(e) {
    const r = canvas.getBoundingClientRect();
    ray.setFromCamera(
      new T.Vector2(((e.clientX - r.left) * 2) / r.width - 1, 1 - ((e.clientY - r.top) * 2) / r.height),
      orbit.object,
    );
    const p = ray.ray.intersectPlane(plane, new T.Vector3());
    if (!p || (!drag && (Math.abs(p.x) > nav.W || Math.abs(p.z) > nav.H))) return null;
    return [Math.round(T.MathUtils.clamp(p.x, -nav.W, nav.W)), Math.round(T.MathUtils.clamp(p.z, -nav.H, nav.H))];
  }
  // Keep vertex handles selectable at both ends of a tilted map.
  function nearVertex(q, e) {
    const r = canvas.getBoundingClientRect();
    const point = new T.Vector3(q[0], 0, q[1]).project(orbit.object);
    return (
      Math.hypot(
        ((point.x + 1) * r.width) / 2 + r.left - e.clientX,
        ((1 - point.y) * r.height) / 2 + r.top - e.clientY,
      ) < 10
    );
  }
  const distance = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  function point(p, e) {
    const hit = selected?.points?.find((q) => nearVertex(q, e));
    if (hit) {
      remember();
      drag = hit;
      return;
    }
    const m = markers().find((m) => distance([m.x, m.z], p) < (m.type === 'pile' ? 5 : 8));
    if (m) {
      select(m);
      remember();
      drag = m;
      return;
    }
    select([...polys()].reverse().find((a) => contains(a.points, ...p)) ?? null);
  }
  canvas.addEventListener(
    'pointerdown',
    (e) => {
      if (!overlay.visible || e.button !== 0) return;
      e.stopImmediatePropagation();
      canvas.setPointerCapture(e.pointerId);
      const p = pos(e);
      if (!p) return;
      if (type === 'probe') {
        if (probe.length === 2) {
          probe = [];
          path = [];
        }
        const at = nav.cell(...p);
        if (Math.abs(p[0]) >= nav.W || Math.abs(p[1]) >= nav.H || nav.state[at] === 2) {
          status('Pick a walkable cell.');
          return;
        }
        probe.push(nav.center(at));
        if (probe.length === 2) path = findPath(nav.state, nav.danger, ...probe.map((pt) => nav.cell(...pt)));
        render();
      } else if (!type) point(p, e);
      else if (kinds[type]) {
        if (draft.length >= 3 && nearVertex(draft[0], e)) finish();
        else if (!draft.length || distance(p, draft.at(-1)) > 0) {
          draft.push(p);
          draw();
        }
      } else {
        remember();
        let m = type !== 'pile' && markers().find((x) => x.type === type);
        if (!m) {
          m = { name: titles[type] + (type === 'pile' ? ' ' + (nav.piles.length + 1) : ''), type };
          d().markers.push(m);
        }
        [m.x, m.z] = p;
        select(m);
      }
    },
    true,
  );
  canvas.addEventListener('pointermove', (e) => {
    if (!overlay.visible || (!drag && !draft.length) || e.buttons & 6) return;
    const p = pos(e);
    if (drag) {
      if (Array.isArray(drag)) [drag[0], drag[1]] = p;
      else [drag.x, drag.z] = p;
    } else cursor = p;
    draw();
  });
  canvas.addEventListener(
    'pointerup',
    (e) => {
      if (!overlay.visible || e.button !== 0) return;
      e.stopImmediatePropagation();
      if (drag) {
        drag = null;
        render();
      }
    },
    true,
  );
  canvas.addEventListener('contextmenu', (e) => {
    if (!overlay.visible || !selected?.points || selected.points.length <= 3) return;
    const i = selected.points.findIndex((q) => nearVertex(q, e));
    if (i >= 0) {
      remember();
      selected.points.splice(i, 1);
      render();
    }
  });
  canvas.addEventListener('dblclick', (e) => {
    if (!overlay.visible || !selected?.points) return;
    const p = pos(e),
      verts = selected.points;
    if (!p) return;
    if (verts.some((q) => distance(q, p) < 1)) return;
    const i = verts.findIndex((q, j) => {
      const r = verts[(j + 1) % verts.length];
      return distance(q, p) + distance(p, r) - distance(q, r) < 0.35;
    });
    if (i >= 0) {
      remember();
      verts.splice(i + 1, 0, p);
      render();
    }
  });
  function enable(v) {
    overlay.visible = v;
    $('left').classList.toggle('planning', v);
    $('navigation').classList.toggle('on', v);
    $('navtools').hidden = !v;
    $('navigation').textContent = v ? '← Return to scene' : 'Navigation & spawns';
    if (v) start('');
    else {
      drag = null;
      cursor = null;
      canvas.style.cursor = 'default';
      changed();
      invalidate();
    }
  }
  function key(k) {
    if (k === 'escape') start('');
    if (k === 'delete') remove();
    if (k === 'enter' && kinds[type]) finish();
    if (k === 'backspace') {
      draft.pop();
      draw();
    }
  }
  return { enable, key, render, select, active: () => overlay.visible };
}
