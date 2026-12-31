# The Sunken Arch

Dive through the opening beneath the dolphin. Chart the reef, wake three shrines with sonar, then swim through the gold gate in the eastern arch near the surface. Collect all 20 sun pearls and find three secret relics for an extra challenge.

![The Sunken Arch gameplay at 1280 by 720](gameplay.png)

[Watch the jump, prism venom and Kraken encounter](breach.mp4)

![Sonar lighting the Kraken chamber](abyss.png)

## Play

Run `cargo run --offline` from the project directory if dependencies are cached, or `cargo run` for a first build. If you move the binary, copy the `assets` directory alongside it.

| Move | Controls |
| --- | --- |
| Swim | WASD, arrows or left stick |
| Dash | Space, Shift or gamepad south |
| Leap | Swim up through the surface. Dash just before takeoff for a higher arc. |
| Flip | Hold Space through takeoff or tap dash early in the jump |
| Steer in the air | Left and right |
| Scan and attack | Tap or hold E, F or gamepad west |
| Expand or collapse the chart | M |
| Toggle prism venom visuals | T |
| Toggle sound effects | N |
| Toggle detailed diagnostics | F3 |
| Save a gameplay screenshot | F12 |
| Restart after clearing the level | R |

## Read the reef

The three blue rings and the gold exit are visible from the start. Explore slowly to chart nearby passages, or fire sonar to reveal a much larger area through the rock. The chart remembers your discoveries until you restart. The white marker shows your position and heading.

- Red contacts are enemies. One clear pulse defeats a jellyfish. A hunter needs two pulses. Rocks block attacks.
- Green vents refill your air and set a checkpoint. You can also breathe at the surface. When air runs out, health starts dropping. If you lose all health, you recover at the last checkpoint with a ten-second time penalty.
- Gold pearls replenish a little health and air. Small purple map markers indicate temporary powers. A pink crystal gives 14 seconds of faster swimming. A blue one shields you from contact for 18 seconds.
- A shrine ring fills green when activated. Once all three are lit, return to the gold marker.

## Into the abyss

The deeper you dive, the less you can see. Hold sonar to light the cave. Each ping reveals the shape of nearby rock for a few seconds. Three patches of false rock dissolve permanently for this run when the pulse reaches them. Look for large violet dots in the newly opened passages. Each relic restores health and gives 22 seconds of protection.

Puffers swell when you approach. Contact triggers seven seconds of shifting colours and camera roll. Press **T** to disable those effects at any time. Watch for the blue lure of an eel before it lunges. In the lowest chamber, sonar briefly interrupts the Kraken’s pull. Dash past it or land eight hits for a full refill of air and health.

## Rendering

Bevy 0.19 uses a perspective camera over a fixed XY swim plane. The dolphin deforms with its stroke. Shared rock, coral and ruin meshes frame 143 open maze cells and six hidden cells. Water, stone and sky share a procedural 256 × 256 noise texture. The sunset, surface reflections and light shafts are shader effects. Local glow uses small falloff sprites. Sound effects are synthesized once at startup.

The window starts at 1280 × 720 with MSAA off. Linux on ARM64 skips the directional shadow map. Performance on Raspberry Pi 4 has not been measured.

The preview cuts between three encounters captured in Bevy with scripted inputs and a fixed simulation step. It is silent and includes moving rainbow patterns. Their FPS counters are not benchmarks.
