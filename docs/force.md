# force layers

turn on **settings → extra tools → physics editor**. open **force** next to
physics and choose a preset. each click creates a separate teal timeline row
at the playhead. pick a row in the window if fields overlap.

| preset | default behavior |
| --- | --- |
| wind | pushes along the arrow inside a circle |
| explosion | kicks outwards once on each filled key |
| gravity | adds downward acceleration over the whole scene |
| attraction | pulls towards the centre |
| vortex | pushes clockwise around the centre |

## animate a gust

1. add a dynamic body in physics or a particle emitter in particles. keep
   the force and its targets on the same 2d timeline.
2. add wind. drag the centre to move it, the square for radius and the arrow
   for direction. ctrl-drag the centre vertically to change strength.
   shift constrains movement, rounds radius to 10 px or snaps angles to 15°.
3. move the playhead forward, press f6 and change the field. editing a held
   frame also makes a key. select a cell between the keys and create a
   motion tween. the usual easing and rotation controls apply. editing
   inside the span splits it into two tweens.
4. turn on physics or particles preview and scrub. use f7 to stop the field
   at a blank key. to resume after a blank, use **add force key here**.
5. bake in physics or particles for ordinary animation playback and exports.
   rebake after changes. live q0player simulations use the fields directly.

## timing and scope

**continuous** applies acceleration in pixels per second squared on every
frame, including holds. **pulse on keys** applies a velocity change in pixels
per second on entering a filled key. a pulse does not repeat during solver
substeps or while a live game holds the same frame. the resulting movement
first appears on the next frame. choose continuous for an animated outward
push between explosion keys.

**pro** adds numeric coordinates, whole-scene reach, edge fade and separate
switches for bodies, liquid and particles. position, radius, direction and
strength belong to keys. timing mode, reach mode, fade and target switches
belong to the entire layer. fields add together, including with physics
world gravity. set world gravity to zero to control it entirely with keys.

hide the layer to mute it. lock it to keep it active while preventing edits.
closing the force window hides the handles. force projects use q1s v53,
including inside q0s. projects without force layers keep their existing
version selection.
