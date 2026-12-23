# Plastic Battalion

A real-time strategy game about plastic toy soldiers, fought across bedrooms, kitchens and back gardens.

Built from scratch for Windows and Linux, with its own engine.

> [!NOTE]
> This is a pre-alpha. Gather plastic, build a base, train soldiers, build vehicles and destroy every enemy building, against the computer or a friend on the same network.

## Trying it

Download the latest version from [Releases](https://github.com/Hoyle95/plastic-battalion/releases), unzip it and run `plastic-battalion.exe`. Windows only for now.

Windows may say it protected your PC, because the game isn't signed. Choose **More info**, then **Run anyway**.

You need a graphics card with Vulkan 1.3 and an up to date driver.

## Feedback wanted

The game is being tested on as many different computers as possible, so your results really help, good or bad.

1. **Run the benchmark:** press **F3** and wait about 25 seconds. It tries four army sizes and saves the results in `plastic-battalion-benchmark.txt`, next to the game.
2. **Show the stats:** press **F1** to show or hide your frame rate, graphics card and timings.
3. **Take a screenshot:** press **F12**. The picture is saved next to the game. Leave the stats showing if something looks wrong or runs slowly.

Then [open an issue](https://github.com/Hoyle95/plastic-battalion/issues) with the results, any screenshots, and what you saw. If the game doesn't start, say which graphics card you have and what the message said.

## Command panel

Choose **Skirmish**, select a map and click **Start Skirmish**. The preview shows bulldozer spawns, brick piles and obstacles. The list includes Tabletop and exported `.pbmap` files in `art/` and `maps/` or their immediate subfolders. Choose **Browse Maps** to open another export. **Battle Mode** also offers fixed armies of 500 to 5,000 soldiers. During a battle, **Esc** cancels the current order or building selection first, then opens the menu. Solo play pauses while the menu is open. Use **New Battle** then **Skirmish** to change maps. Multiplayer keeps running.

- Click the tactical map to move the camera. The outline marks its focus.
- Each side starts with one bulldozer and 400 plastic. Right-click to drive. Press **V** or click **HQ** and choose clear ground anywhere on the map. The bulldozer drives there and builds your first HQ for free. Select the completed HQ and press **T** to train your first dump truck for 80 plastic.
- Once the HQ is ready, click **Bulldozer** or press **B** to select your bulldozer, then choose a building and click near your base. Shift queues multiple sites. Additional HQs cost 800 plastic.
- **Stop** or a move order pauses construction. Select the bulldozer and right-click an unfinished site to prioritize it, or click **Work** to resume the oldest site. An operational HQ replaces a destroyed bulldozer after 15 seconds if army capacity allows.
- Select HQ to train trucks or a barracks to train soldiers. **T** adds to the queue and **G** cancels. Hold Shift for five. Right-click to set the rally point.
- Select the bulldozer and press **N** to build a **Vehicle Depot** for 300 plastic. Select the completed depot and press **Z** for a rapid-fire half-track (90), **X** for a heavy tank (180), or **C** for long-range artillery (220). Right-click sets the rally point. **G** cancels and refunds the last order.
- At the Vehicle Depot, press **V** to train a **Medic** for 120 plastic in 10 seconds. This unarmed ambulance heals the most wounded visible friendly infantryman within 16 cm for up to 25 HP each second, even while moving. Select it to see the range ring. A green pulse marks treatment.
- Artillery shells explode where they land. Enemy units and structures within 10 cm take damage that falls off with distance. Friendly units and structures are safe.
- Select the bulldozer, press **L** or click **Wall**, then drag and release to build a line. A click places one section. Hold **Shift** to keep drawing, or press **Esc** to cancel. Each section costs 12 plastic, takes 2 seconds to build and has 900 HP. Join lines at an existing section without paying twice. Walls, barriers, traps and mines alone cannot keep a defeated base in play.
- With the bulldozer selected, **J** builds a **Pillbox** (160 plastic) that automatically fires at enemies within 34 cm. **K** builds a **Barrier** (35), a wide reinforced wall.
- **Y** lays **Spikes** (35) that repeatedly damage enemies. **U** lays a **Glue trap** (25) that reduces enemy speed to a quarter. Both stay active until destroyed.
- **I** places a **Mine** (30) that blasts enemies within 7 cm. **O** places an **AT mine** (55) that hits only vehicles within 4 cm. Both trigger once when an eligible enemy gets within 3 cm. Friendly units can cross safely.
- With the **Barracks** selected, press **K** to train a **Mortar** (90 plastic, 8 seconds). Its shells arc over walls up to 60 cm away and damage enemies within 8 cm of the landing point.
- Select a tower and press **Z** for a flamethrower (90 plastic), **X** for a machine gun (120) or **C** for a sniper (150).
- Choose **Truck** to select your haulers. Right-click a pile on the table or tactical map to gather plastic, or choose **Auto** to resume automatic hauling.
- Click a unit portrait at the lower left to select all surviving units of that type. Hold **Shift** to add a type. A gold outline marks selected types. A split count shows how many you selected out of the total, and the bar shows their average health.
- Choose **Move** or **Attack**, then click a target. Esc or right-click cancels targeting. **Stop** halts the selection.
- Choose **Assign**, then a squad slot below the map to save your selection. Click its number to recall it. **Ctrl + 1–9** saves a squad and **1–9** recalls it.
- **Settings** changes display options for the current session. VSync and background blur start on. The frame limit starts at Unlimited, so VSync can still pace frames to the display. **Shift+M** toggles the narrator while keeping captions and effects active. **M** toggles all sound. **-** and **=** adjust the volume in 10% steps. The game remembers your audio settings.
- The pause menu also includes the camera reset, screenshot, benchmark and field manual. Starting a benchmark replaces the solo battle.

## Playing with a friend

Both players need the same lobby build. Earlier builds use a different multiplayer protocol. Choose **Multiplayer**, then **Host Map** to select a map and **Use Map** to confirm. **Host Mode** switches between bases and fixed armies.

1. Press **F9** to host a lobby. Share the address shown with the other player. If Windows asks, let the game use private networks.
2. The guest presses **F10**, types that address and presses Enter. The game uses an identical local map when available. Otherwise the host sends the selected map automatically. The guest checks the file before joining and keeps it in memory, leaving Workshop files unchanged.
3. When both players are in the lobby, the host clicks **Start Match** or presses **Enter**. If the guest leaves before the match starts, the host can wait for another player.

The host is the green army. To play over the internet, the host has to forward TCP port 24680 on their router, and the friend types the host's internet address.

Only play with people you trust: the game connects you directly, so you can see each other's address, and nothing you send is encrypted.

## What's new

See the [changelog](CHANGELOG.md).

## Workshop

Select **Workshop** on the title screen or run **editor/Workshop.cmd**. The editor uses the same Rust executable, Vulkan renderer and RmlUi controls as the game. Open a project with **--project** or start the sample scene with **--editor**. Press **F5** to playtest the current edits in a separate game window. See [Workshop controls and file formats](editor/README.md).

## Building it

You need [Rust](https://rustup.rs) and a graphics card with Vulkan 1.3. You also need CMake 3.24 or newer and a C++17 compiler. On Windows use the Visual Studio C++ build tools. On Linux install SDL3 and pkg-config.

The first build downloads hash-pinned RmlUi 6.3 and FreeType 2.13.3 sources using CMake. Both libraries are statically linked. The UI documents, fonts and icons are embedded in the executable. To edit the layout, see `ui/battle.rml` and `ui/battle.rcss`. For automated screenshots, `--capture` skips the title screen unless you also pass `--menu`.

    cargo run --release

Run `cargo run --release -p forge -- sounds effects` to regenerate the 32 sound clips and six combat effect meshes. Use `--no-sound` for silent play or `--sound` to enable playback during a capture. With `--record battle.raw`, the game writes 48 kHz stereo audio as interleaved little-endian 32-bit floats on exit.

## How to play

- Train dump trucks at the completed HQ. They automatically collect plastic from brick piles and broken soldiers.
- Use the bulldozer to build a barracks, then make soldiers there. A depot near a pile makes the trucks' trip shorter. Towers guard your base
- The first attack comes after about three minutes
- Destroy the starting bulldozer before its HQ is ready, or destroy every enemy building once construction has begun.

## Controls

- Move: WASD or arrow keys
- Zoom: mouse wheel
- Turn and tilt: hold the middle mouse button and drag, or use Q and E to turn, R and F to tilt
- Choose soldiers: left click one, or drag a box around them. Hold Shift to add more, or Shift and click one to leave them out
- Choose every soldier of the same kind in view: double click one
- Choose all combat units with Ctrl and A
- Send them: right click. They keep marching, and shoot at what is in front of them
- Hold **Ctrl** and drag the right mouse button to draw a formation. Units spread along the stroke, forming extra ranks on shorter lines.
- Hold **Shift** and right-drag from a corner to size a square grid. Each diamond marks a destination. Release to move or press **Esc** to cancel.
- Attack: right click an enemy, or hold Ctrl and right click the table. They stop to fight whoever they meet on the way
- Press B to select the bulldozer. Choose a building or press Z, X, C, V or N, then click near your base. Hold Shift to queue more than one
- Make soldiers or trucks: click the building, then press T. G cancels one. Hold Shift for five
- Choose where new soldiers gather: click the barracks, then right click the table. A flag marks the place, and a trail shows the way
- Send trucks to a pile: choose them, then right click it. Right click your headquarters to let them choose for themselves
- Look somewhere else: click the small map
- New battle, once this one is over: Enter
- Stop: H
- Save a group: Ctrl and 1 to 9. Choose it again: 1 to 9
- Big battle without bases: F5 to F8 (500, 1,000, 2,500 or 5,000 soldiers). Enter goes back to a match with bases
- F1 stats, F2 vsync, F3 benchmark, F4 background blur, F11 full screen, F12 screenshot, Home resets the view, Esc cancels placement, deselects a building or opens the menu

## Licence

Copyright (C) 2026 Hoyle95

**Code: [GNU GPL, version 3](LICENSE).** You can use it, change it, share it and sell it. If you release a changed version, you must share its code under the same licence. This covers the game code, including the shaders in `assets/shaders`. It comes with no warranty.

**Models, art and sound: [CC0](assets/LICENSE).** This covers everything in `assets` except `assets/shaders`. Use them for anything, such as renders, videos, 3D printing or your own game, and sell what you make if you like. The same goes for screenshots and videos of the game. No credit needed.

**The Plastic Battalion name, logo and branding are not included in either licence.** If you release your own version, it needs a different name and logo. See the [name and branding policy](BRANDING.md).

Jersey 10 is distributed under the [SIL Open Font License](ui/OFL.txt). The licences of other software in the game are in [THIRD-PARTY.txt](THIRD-PARTY.txt).
