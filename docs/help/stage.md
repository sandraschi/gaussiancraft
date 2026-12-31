# Stage: put things into a world

Open a splat and look at the **Stage** panel (View > Stage Panel). What you add there is kept in
a small file of its own in the data folder. The splat file never changes.

## What you can add

Press a button after **Add:**, choose the file if one is needed, then click the place in the scene.

- **Picture**: a PNG, JPEG or WebP on a frame.
- **Video**: a video playing on a screen, with its sound coming from there.
- **Person**: a simple built-in figure that breathes and waves when you come near.
- **Model**: your own .glb, with its movements if it has any.
- **Portal**: a round door to another splat. Walk into it or double-click it.
- **Sound**: a sound that gets louder and turns left or right as you move.
- **Note**: a pin with a text that shows when you come near, read aloud if you like.

Click a thing, in the scene or in the list, to change, move, hide or remove it.
**Undo stage change** takes the last change back.

## Sky, weather, sound

A sky of two colours or from a panorama picture (2:1), weather (snow, rain, embers, fireflies or
dust), a colour for the light, and a sound that plays everywhere.

**Units per metre** tells how large the world is. Walking speed, eye height and Measure use it.

## Moving

- **Walk (G)**: W A S D to walk, Shift to run, drag or use the arrow keys to look around. A world
  with a collider (the .glb that World Labs makes beside the splat) has a floor and walls. Without
  one, use **Set floor: click a place**. With neither, E and Q change the height.
- **Turn slowly**: the view goes around the scene by itself.
- **Position**: shows where you are, where you look, and the speed of drawing.
- **Measure**: click two places to get the distance.
- **Full screen (F11)**: only the scene. F11 or Esc brings the window back.

## Views, tour, film

**Save this view** remembers where you are. **Play tour (T)** goes from one saved view to the next,
with each view's text shown and, if you like, read aloud. **Film (MP4)** saves the tour as a video;
without saved views it is one turn around the scene. A long film takes minutes.

## Separate programs

- FFmpeg: videos, sounds and films.
- eSpeak NG: reading aloud. Without it the texts are only shown.

Neither is downloaded for you. Settings > Engines shows whether they were found.

## Good to know

- A film has the background sound and the texts read aloud, not the sounds that come from a place.
- Texts of notes and views show in the window, not in saved pictures and films.
- Rain and snow go behind the things you added, but are not hidden by the splats.
- On Linux the window plays no sound yet. Films have it.

## For agents and scripts

`splat_stage` over MCP, `gaussiancraft-cli stage --args "@call.json"` on the command line. An open
window shows such a change within a second. With `say`, an agent sends a message to whoever has the
world open.
