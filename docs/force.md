# force layers

turn on **settings → extra tools → physics editor**. open **force** next to
physics and choose a preset. each click creates a separate teal timeline row
at the playhead. search the force list by name or type and click a row to select its layer.
this also lets you pick a field when several centres overlap.

under **settings → general → extra tools → toolbar**, choose **text only**,
**icons only** or **adaptive**. adaptive hides labels in narrow windows.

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
5. in force, use **bake physics** for bodies and liquid, or **bake particles**
   for emitters. these commands use the same range, selection and spacing as
   the corresponding physics or particles window. all visible fields contribute.
   undo reverses each bake. for ordinary animation playback and exports,
   rebake after changes. live q0player simulations use the fields directly.

to turn the field motion itself into editable keys, select a continuous
tween and use **bake tween**. each intermediate frame keeps its eased pose.
pulse layers keep their original keys to avoid triggering extra impulses.

## timing and scope

**continuous** applies acceleration in pixels per second squared on every
frame, including holds. **pulse on keys** applies a velocity change in pixels
per second on entering a filled key. **repeat every** adds another kick every
n movie frames after that key. use zero for keys only. pulses do not repeat during solver
substeps or while a live game holds the same frame. the resulting movement
first appears on the next frame. choose continuous for an animated outward
push between explosion keys.

## choosing targets

both modes let you switch bodies and ropes, liquid and particles on or off.
**collision groups** starts with all groups enabled. type a number or use
the arrows. choose **use only** for the first group and **+ add** for each
additional group. click a numbered chip to remove it or right-click to
keep only that group. **all**, **clear** and **invert** operate on the set.
group 0 includes ungrouped objects.
the filter leaves physical contacts between bodies unchanged.

bodies, ropes and liquid use their existing physics groups. assign a
**force group** in particles for each emitter. it defaults to 1. older
fields start with every group selected.

## shaping a field

**simple** includes quick directions, reverse, local or whole-scene reach,
edge fade, pulse interval and target filters. **pro** also has precise
coordinates and lets you cut out a hollow centre and restrict the field
to a sector. aim the sector using the direction handle. reverse changes
the force direction while keeping the affected area in place.

position, radius, direction and strength belong to keys. timing, region
settings and target filters belong to the entire layer. fields add together, including with physics
world gravity. set world gravity to zero to control it entirely with keys.

hide the layer to mute it. lock it to keep it active while preventing edits.
closing the force window hides the handles. the original force settings use q1s v53. custom group masks,
emitter groups and the new field options require v54, including inside q0s.
keep a copy of your project if you also use an older build.
