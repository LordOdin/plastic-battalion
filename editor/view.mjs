import * as T from 'three';

// The orthographic span and the perspective frustum match at the orbit target.
export function frustumHeight(camera, distance) {
  return camera.isPerspectiveCamera
    ? 2 * distance * Math.tan(T.MathUtils.degToRad(camera.fov / 2))
    : (camera.top - camera.bottom) / camera.zoom;
}

export function setFraming(camera, orbit, direction, height) {
  const perspective = camera.isPerspectiveCamera;
  const distance = perspective ? T.MathUtils.clamp(height / frustumHeight(camera, 1), 0.25, 4000) : 500;
  camera.zoom = perspective ? 1 : T.MathUtils.clamp((camera.top - camera.bottom) / height, 0.025, 200);
  camera.position.copy(orbit.target).addScaledVector(direction, distance);
  camera.updateProjectionMatrix();
  orbit.update();
  camera.updateMatrixWorld();
}

// Fit a world-space box at any yaw or pitch, including models with off-center origins.
export function requiredHeight(camera, box, aspect) {
  const center = box.getCenter(new T.Vector3());
  const inverse = camera.quaternion.clone().invert();
  const slope = camera.isPerspectiveCamera ? frustumHeight(camera, 1) : 0;
  let height = 0.1;
  for (const x of [box.min.x, box.max.x]) {
    for (const y of [box.min.y, box.max.y]) {
      for (const z of [box.min.z, box.max.z]) {
        const local = new T.Vector3(x, y, z).sub(center).applyQuaternion(inverse);
        const extent = Math.max(Math.abs(local.y), Math.abs(local.x) / aspect);
        height = Math.max(height, (2 * extent) / 0.84 + local.z * slope);
      }
    }
  }
  return height;
}

// Fly mode owns the viewport only while enabled. It never writes to the project.
export function flyControls(canvas, camera, invalidate) {
  const keys = new Set();
  const look = new T.Euler(0, 0, 0, 'YXZ');
  let enabled = false,
    pointer = null,
    last = 0;
  const clear = () => {
    keys.clear();
    pointer = null;
  };
  window.addEventListener('blur', clear);
  window.addEventListener('keyup', (e) => keys.delete(e.code));
  window.addEventListener(
    'keydown',
    (e) => {
      if (!enabled || e.target.tagName === 'INPUT' || e.ctrlKey || e.metaKey) return;
      if (['KeyW', 'KeyS', 'KeyA', 'KeyD', 'KeyE', 'KeyQ', 'ShiftLeft', 'ShiftRight'].includes(e.code)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        keys.add(e.code);
      }
    },
    true,
  );
  canvas.addEventListener(
    'pointerdown',
    (e) => {
      if (!enabled) return;
      e.stopImmediatePropagation();
      canvas.setPointerCapture(e.pointerId);
      pointer = e.pointerId;
      canvas.style.cursor = 'grabbing';
    },
    true,
  );
  canvas.addEventListener(
    'pointermove',
    (e) => {
      if (!enabled) return;
      e.stopImmediatePropagation();
      if (pointer !== e.pointerId) return;
      look.y -= e.movementX * 0.003;
      look.x = T.MathUtils.clamp(look.x - e.movementY * 0.003, -1.56, 1.56);
      camera.quaternion.setFromEuler(look);
      invalidate();
    },
    true,
  );
  function end(e) {
    if (!enabled) return;
    e.stopImmediatePropagation();
    pointer = null;
    canvas.style.cursor = 'grab';
  }
  for (const type of ['pointerup', 'pointercancel', 'lostpointercapture'])
    canvas.addEventListener(type, end, true);
  canvas.addEventListener(
    'wheel',
    (e) => {
      if (!enabled) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      camera.translateZ(Math.sign(e.deltaY) * 3);
      invalidate();
    },
    { capture: true, passive: false },
  );
  return {
    get active() {
      return enabled;
    },
    set(value) {
      enabled = value;
      clear();
      last = performance.now();
      look.setFromQuaternion(camera.quaternion, 'YXZ');
      canvas.style.cursor = value ? 'grab' : '';
    },
    step() {
      if (!enabled) return;
      const now = performance.now(),
        dt = Math.max(0, Math.min(0.05, (now - last) / 1000));
      last = now;
      if (!keys.size) return;
      const delta = (a, b) => Number(keys.has(a)) - Number(keys.has(b));
      const speed = keys.has('ShiftLeft') || keys.has('ShiftRight') ? 105 : 28;
      const move = new T.Vector3(delta('KeyD', 'KeyA'), 0, delta('KeyS', 'KeyW')).applyQuaternion(
        camera.quaternion,
      );
      move.y += delta('KeyE', 'KeyQ');
      camera.position.addScaledVector(move.normalize(), speed * dt);
      invalidate();
    },
  };
}
