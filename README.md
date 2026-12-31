# The Sunken Arch

Swim through the gap between the shelves, wake three crystals with sonar, then enter the glowing portal in the last arch on the right. Surface or swim into the bubble vent below the ruins to refill your breath.

![The Sunken Arch gameplay at 1280 by 720](gameplay.png)

[Watch the jump and flip](breach.mp4)

## Run

From the project directory, run `cargo run`. If you move the executable, copy the `assets` directory alongside it.

| Action | Key |
| --- | --- |
| Swim | WASD or arrows |
| Dash underwater | Shift or Space |
| Jump | Swim upward through the surface. Dash near the surface for more height. |
| Forward flip | Hold Space through takeoff, or tap Space or Shift early in the jump. |
| Steer in the air | A and D or left and right arrows |
| Sonar | E or F |
| Toggle detailed diagnostics | F3 |
| Save a gameplay screenshot | F12 |
| Restart after clearing the level | R |

## Rendering

Bevy 0.19 uses a perspective camera over a fixed XY swim plane. The dolphin is a deformable mesh, and the ruins, reef and HUD icons are generated at startup. The water and stone shader shares one procedural 256 × 256 texture for waves, caustics and surface detail. The sonar shader draws three narrow bands with a brighter forward arc.

The window starts at 1280 × 720 with MSAA off. Linux on ARM64 skips the directional shadow map. This profile has not been benchmarked on Raspberry Pi 4.

The gameplay screenshot and 30 FPS video were captured in Bevy with scripted inputs and a fixed simulation step. The on-screen FPS in those captures is not a performance benchmark. The game generates its visuals procedurally and loads only the WGSL shaders from disk.
