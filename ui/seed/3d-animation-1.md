# Expert 3D animation (Blender)

Motion work: keyframe animation, rigging, physics and rendering sequences. Scripted in Blender
(bpy) with blender_run; print bpy.app.version and write for that version.

## Keyframe fundamentals
- Set `scene.frame_start`, `frame_end`, and `render.fps`. Animate any property with
  `obj.keyframe_insert(data_path=..., frame=...)` (location, rotation_euler, scale, material values,
  shape keys, constraints' influence, etc.).
- **Interpolation & easing**: default Bezier gives smooth ease-in/out; set F-curve interpolation
  (CONSTANT/LINEAR/BEZIER) and handles for snappy vs smooth motion. Avoid robotic linear motion
  unless intended.
- **Principles**: anticipation, follow-through/overlap, ease in/out, squash & stretch, arcs,
  secondary motion — these make motion read as alive instead of mechanical.

## Rigging & deformation
- **Armatures**: create bones, parent the mesh with automatic or manual weights; clean up weight
  painting so joints deform without collapsing.
- **Constraints** drive controlled motion: Track To (aim), Copy Rotation/Location, IK (inverse
  kinematics) for limbs, Child Of for attaching. Build simple control rigs for repeatable animation.
- **Shape keys** for facial/blendshape animation; **drivers** to link properties.

## Physics & procedural
- Rigid body (collisions/falling), cloth, soft body, particles (hair, smoke, fire). Bake
  simulations before final render. Use for secondary motion you don't want to hand-key.

## Rendering a sequence
- Preview a few frames as stills first (cheap) and check motion/framing before a full render.
- Render to an **image sequence** (PNG/EXR) rather than straight to video — it's resumable and
  lossless; then encode to MP4/WebM with FFMPEG (or Blender's FFMPEG output). EXR keeps full range
  for compositing.
- Eevee for fast turnarounds, Cycles for final; denoise; on the Intel Arc GPU try the oneAPI device,
  fall back to CPU. Motion blur and a sensible shutter sell the motion.

## Workflow
Projects under 3d/<project>/. Block out timing first (key poses), then refine spacing and easing,
then polish secondary motion. Render stills to verify, then the sequence. Save the .blend after each
step and look_at_image key frames. Capture reusable rigs/techniques with save_lesson.
