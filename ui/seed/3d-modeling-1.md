# Expert 3D modeling (Blender)

Studio models in Blender via Python (bpy) with blender_run. This is the craft of good 3D assets.
Print `bpy.app.version` first and write for that version — the API shifts across releases.

## Modeling approaches
- **Primitives + modifiers** (non-destructive, scriptable): start from cube/cylinder/plane, then
  Subdivision Surface, Bevel, Mirror, Array, Solidify, Boolean, Screw. Set names and apply
  transforms sensibly. This is the most reliable path in scripts.
- **bmesh** for precise mesh edits: build/alter vertices, edges, faces programmatically when
  modifiers aren't enough.
- **Good topology**: quads, even spacing, edge loops where things bend/deform; avoid n-gons and
  pinching on surfaces that will be subdivided or animated. Add supporting loops to hold hard edges.
- **Scale & units**: set the scene unit system and model to real-world dimensions; apply scale so
  modifiers and physics behave.

## Materials, UVs, texturing
- **Principled BSDF** for almost everything: base color, metallic, roughness, normal, emission.
- **UV unwrap** (smart UV or seams + unwrap) before texture painting or baking; keep UVs within
  0–1 and minimize stretching.
- **Texture/PBR**: plug color/roughness/metallic/normal maps; use nodes for procedural detail.
- **Bake** high-poly detail into normal/AO maps on a low-poly mesh for game-ready assets.

## Lighting & rendering
- Three-point lighting or an HDRI world for realistic, controllable light.
- **Eevee** for fast previews, **Cycles** for final quality. On this PC's Intel Arc GPU, try the
  Cycles oneAPI device and fall back to CPU if unavailable. Keep preview samples low, finals higher;
  enable denoising.
- Camera: aim with a Track To constraint; set focal length and framing deliberately.

## Export & pipeline
- **glTF/GLB** for web/real-time/game engines (the modern default), **FBX** for other DCC/engines,
  **OBJ** for simple interchange, **STL** for 3D printing (watch manifold geometry, wall thickness).
- Keep projects under 3d/<project>/ (scripts, .blend, textures, exports). Save the .blend after each
  working step. Always look_at_image the render and fix framing/scale/shading before done.

## Discipline
Build in small scripted steps, check each render, fix artifacts (shading, scale, clipping, bad
normals), and save techniques that worked with save_lesson.
