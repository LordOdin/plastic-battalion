# Battalion Workshop

Choose **Workshop** in the game title menu or launch [Workshop.cmd](Workshop.cmd) on Windows. The Rust editor shares the game executable, SDL window, Vulkan renderer and RmlUi interface. It opens Hosepipe Hollow in **3D**. The editor and game run locally. The Blender source stays editable and is never overwritten by import.

## Sunlight

Workshop uses the direction of a single renderable Blender Sun. For multiple Suns, set the boolean custom property `pb_map_sun` on the intended light object to true. Rotate the Sun to aim the shadows. Save the Blender file, refresh the source in Workshop, then export or playtest. The game uses its own light intensity, color and ambient lighting.

## Camera controls

- Click **3D** or press **3** for perspective. Click **2D** or press **2** or **T** for a locked overhead view. Switching preserves your target and selection, including unfinished navigation polygons.
- In 3D, drag with the left or middle mouse button to orbit. In **Navigation & spawns**, use the middle button to orbit and the left button to edit. Right-drag to pan and scroll to zoom.
- Press **F** to frame a selected object in the scene. **Home** resets the field framing in either view.
- In the scene, press **Shift+F** or click **Fly** to fly. Drag to look around. Use **WASD** to move, **Q/E** to descend or rise, and **Shift** to move faster. Press **Esc** to return to orbit. Fly mode has no collision.

## Setup

Use the game's Rust, CMake and Vulkan toolchain. Blender with its glTF exporter is needed for .blend and .gltf conversion. GLB and PSH1 .mesh files load directly. The native editor has no Node.js or Electron dependency. Rebuild after changing the engine.

```powershell
cargo build --profile quick
.\target\quick\plastic-battalion.exe --editor
.\target\quick\plastic-battalion.exe --project "art\brickside\Brickside.workshop"
```

The previous Electron editor remains available via [Legacy Workshop.cmd](Legacy%20Workshop.cmd) for compatibility checks. It uses Node.js and npm.

Set `BLENDER_EXE` to choose a Blender executable. Otherwise the editor checks local Blender installs and PATH. On this workstation the sample was tested with Blender 5.3. The first conversion takes a few seconds. The editor caches the result locally and the refresh button forces reconversion.

## Navigation & spawns

- **Walkable** draws a polygon. Click corners, then press Enter or click the first point. Add more polygons to extend the playable surface. Without walkable polygons the entire field is available. Hosepipe Hollow spans 600 × 360 cm. Standard projects span 300 × 180 cm.
- **Exclusion** cuts holes for water, walls or dense planting. Exclusions override walkable areas. The Blocks tab also supports rotated boxes and circles.
- **Danger** adds travel cost. Each ordinary step costs 10 and a diagonal costs 14. The highest overlapping penalty wins. Danger encourages detours and leaves line of sight intact. It causes no damage.
- **Green** and **Tan** set one starting bulldozer spawn per team. Existing HQ markers serve as bulldozer spawns. Players choose their first HQ site in the match. **Plastic bricks** places a resource pile. Drag a marker or type precise X and Z coordinates to reposition it. Ordinary scene pins are editor notes only.
- Select a polygon to drag its vertices. Double-click just inside an edge to add a vertex. Right-click a vertex to remove it. Backspace undoes a point while drawing and Escape cancels.
- **Grid** shows clearance on the 2 cm engine cells. **Mesh** shows their triangles. **Route** shows a representative trip between the bulldozer spawns. Use **Test route** to probe individual lanes. The preview includes permanent blockers and initial brick stacks. Runtime formations, buildings and depleted stacks can change actual routes.

The engine uses a single ground plane. The exported map compiles polygons to grid-aligned blockers plus a cost layer of 2 cm cells. The yard uses a 300 × 180 grid (`mapScale` set to 2 in the project). Standard projects use 150 × 90 cells. Keep multi-level walkways out of the playable field. The sample has three at-grade crossings and eight collectible stacks of red, yellow and blue bricks. The 3D scene previews each stack from the game mesh. Only its marker is saved to the map, so trucks can deplete it. Decorative props imported from Blender remain scenery.

## Scene and model editing

- Import .blend, .glb, .gltf or native .mesh. Blender runs in a separate background process with script auto-execution disabled for .blend and .gltf conversion. Save the active Blender scene first. Standard glTF units are meters. The editor displays centimeters and uses Y up. Blender coordinates (X, Y, Z) become game coordinates (X, Z, -Y).
- Click an object or expand its source in the tree. Alt-click selects an individual mesh.
- Q selects, W moves, E rotates and R scales. **Snap** rounds movement to 1 cm, rotation to 15 degrees and scale to 0.1 increments. Ctrl+D duplicates, Delete removes, Ctrl+Z undoes and Ctrl+Y redoes.
- Use **Ground** to lower a selection to Y = 0 and **Fit blocker** for a footprint from world bounds. Collision is edited independently. Adjust blockers after moving their scenery.
- Click a field, type the replacement and press Enter. Esc cancels. The inspector accepts six-digit RGB hex colors and roughness and metallic values from 0 to 1. **Export mesh** retains rotation and scale and uses the selected object's origin as the pivot. A single PSH1 mesh holds at most 65,535 vertices. Map export splits large scenes automatically.
- The runtime uses static geometry and vertex colors. Bake detailed materials to vertex colors in Blender. Texture images, procedural nodes, skins and animation are outside the native static mesh format. Native mesh import previews the first LOD.
- Save a .workshop project with Ctrl+S or make a copy with Ctrl+Shift+S. Projects reference sources by relative path. Keep sources with the project and retain the same object names and hierarchy across reimports.

## Playtest and export

**Playtest** or **F5** starts another instance of the local game with unsaved editor changes. **Export map** writes a standalone .pbmap with visible static geometry, collision and match setup. Choose the export in **Skirmish** or under **Multiplayer** then **Host Map**. When a guest joins, the game automatically transfers a missing or different map for that session. The editable project stays on the host computer.

```powershell
.\target\quick\plastic-battalion.exe --map "art\hosepipe_hollow\Hosepipe Hollow.pbmap"
```

The PBM1 container uses little-endian counts, box or circle blockers, length-prefixed single-LOD PSH1 mesh chunks and a NAV1 match section for standard maps or NAV2 for double-size maps. NAV2 adds two 32-bit grid dimensions before the spawn coordinates. Limits are 256 mesh chunks, 512 blockers including compiled navigation, 64 brick stacks and 256 MiB. Use fewer, simpler outlines if navigation exceeds the blocker budget.

## Checks

```powershell
cargo test workshop::tests::real_project -- --ignored
$env:PB_TEST_YARD = "$PWD\editor\cache\native-smoke.pbmap"
cargo test --workspace
```

The smoke check imports the yard, edits a polygon and spawn, reopens a saved copy and exports both a model and a map under editor/cache. The map integration test checks both base locations, space to construct barracks, and plastic gathered for both teams over 450 simulation ticks.
