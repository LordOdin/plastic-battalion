# Brickside

Two players start at opposite ends of a double yellow boulevard. The cinema and fountain mark the center. The clock tower overlooks the northern street. The southern street runs past the garage and coffee shop.

## Play or edit

- Run **Play Brickside.cmd** from this folder to start a local match against the computer using the quick game build.
- Launch **editor/Workshop.cmd** at the repository root, choose **Open**, and select **Brickside.workshop**. Keep the Blender file beside it. The first load converts the scene to GLB.
- **Brickside.blend** has five cameras, a packed mat print, and individually grouped buildings, trees and cars. The room, furniture and extra loose bricks extend past the 300 × 180 cm playing field.
- Both headquarters, the initial armies and eight collectible resource piles come from the match setup. The scenery remains static. The walkable mat is planar. The three danger polygons increase path cost without dealing damage.
- The engine uses sampled vertex colors. Cycles adds the detailed print, warm bulbs and bounce lighting.

## Sun direction

Move **Map Sun** in the Photography collection above the play mat. It tracks **Sun target** at the center of the mat. Use a rendered view to judge shadows. Save the Blender file, reload the source in Workshop and export or playtest again. The game uses the resulting angle for direct light and shadows, with the bedroom geometry in place. The engine controls brightness and color.

For another Blender map, enable a Boolean custom property named `pb_map_sun` on one Sun object. Its evaluated direction is exported through glTF scene extras. A Sun without a tracking constraint is controlled by rotation. The first visible source with a tagged Sun determines Workshop lighting. Maps without one keep the default game lighting.

## Rebuild

The Blender source is self-contained. Rebuilding from the scripts replaces the Blender file and Workshop project, including manual edits. Save a copy first. Run in this directory with Blender 5.3, Node and the editor dependencies installed.

    blender --background --factory-startup --python-exit-code 1 --python source/build.py -- save
    blender --background --factory-startup --disable-autoexec Brickside.blend --python-exit-code 1 --python ../../editor/convert.py -- staging.glb
    node source/pack.mjs staging.glb

Use Workshop to export after editing a project. The packing script is for the initial unedited layout only. It checks all three roads with the editor navigation functions before writing the game file. The source print is included. To regenerate it, run source/print.py with NumPy, OpenCV, Pillow and the Windows Impact font installed.
