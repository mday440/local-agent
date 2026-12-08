# Building design & 3D tools (for Build, to support Studio)

Build's job here: set up the design toolchain and build the tools/apps Studio needs — automation
scripts, asset pipelines, and small applications that wrap the design programs.

## Install & verify the toolchain (winget)
- **Blender** (3D/animation): Blender.Blender. Driven headless: `blender --background --python s.py`.
- **FreeCAD** (parametric CAD): FreeCAD.FreeCAD. Headless: `freecadcmd s.py`. DWG needs the ODA
  File Converter installed.
- **Inkscape** (vector): Inkscape.Inkscape — CLI `inkscape --export-type=... --actions=...`.
- **GIMP** (raster): GIMP.GIMP — batch via `gimp -i -b`.
- **ImageMagick** (`magick`): ImageMagick.ImageMagick — convert/resize/composite pipelines.
- **FFmpeg**: Gyan.FFmpeg — encode image sequences to video.
Check each with `--version` (via dev_env) and install what's missing before building on top of it.

## Scripting the tools (how the apps should call them)
- **Blender**: generate a Python (bpy) script, run `blender --background --python script.py --`
  with args; parse Blender's stdout for success/errors. Keep scripts versioned under the project.
- **FreeCAD**: `freecadcmd script.py` using Part/PartDesign/Sketcher/TechDraw; export STEP/STL/DXF/PDF.
- **Image/vector**: shell out to ImageMagick/Inkscape/GIMP for batch conversion, thumbnails,
  format changes, and generated assets.
- Always run the external tool in the background (launch_app for anything with a window), capture
  logs, and verify the output file exists and opens.

## Building apps FOR Studio
- A design utility is usually a thin app (Tauri/Electron or a Python/CLI tool) that: takes inputs,
  generates a bpy/FreeCAD/ImageMagick script, runs the engine headless, and returns the output
  (model, render, drawing, batch of assets). Keep the heavy engine out-of-process; your app
  orchestrates and reports.
- Examples: a batch render queue, an asset converter (glb↔fbx↔obj, svg→png at sizes), a parametric
  part generator (parameters → FreeCAD → STEP/STL), a sprite/icon pipeline (svg → padded PNGs).
- Package for Windows like any other app (see desktop-apps / windows-build); Smart App Control stays
  on, so sign if blocked. Pin tool versions and document how to install the external engines.

## Hand-off
Studio designs and drives the tools; when it needs a tool it doesn't have or a custom app, Build
installs/builds it, tests it (actually run it and confirm the output), and hands it back. Build's
deliverable isn't done until the tool runs end-to-end and produces a correct output file.
