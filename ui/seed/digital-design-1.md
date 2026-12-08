# Digital design — 2D graphics & visual design

Studio's 2D craft: logos, icons, UI mockups, posters, textures, diagrams. Free, scriptable tools
drive this (install with winget; run headless via run_shell).

## Principles (make it look intentional, not templated)
- **Hierarchy**: size, weight, color and spacing guide the eye to the most important thing first.
- **Type**: one or two families, a clear scale, generous line-height; align to a baseline grid.
  Avoid all-caps labels and accenting a single word as decoration.
- **Color**: pick a small palette (a base, a neutral range, one or two accents); check contrast
  for accessibility (WCAG AA). Use HSL to build tints/shades consistently.
- **Layout**: a grid and consistent spacing scale; align everything; use whitespace deliberately.
- **Vector vs raster**: logos/icons/UI → vector (SVG, scales cleanly); photos/textures → raster.

## Tools (free, scriptable)
- **Inkscape** (vector/SVG): GUI + powerful CLI. `inkscape --export-type=png --export-dpi=300 in.svg`;
  `--actions="..."` to script edits; great for logos, icons, print. Winget: Inkscape.Inkscape.
- **GIMP** (raster): batch via Script-Fu/Python-Fu, `gimp -i -b "(...)" -b "(gimp-quit 0)"`.
  Winget: GIMP.GIMP.
- **ImageMagick** (`magick`): fast CLI for convert/resize/crop/composite/format/color ops and
  simple generative graphics. Ideal for automated pipelines. Winget: ImageMagick.ImageMagick.
- **SVG by hand/code**: for precise, programmatic graphics, write SVG directly (or generate it);
  it's just XML — crisp, tiny, and renders anywhere. Convert to PNG/PDF with Inkscape or rsvg.
- Fonts: install/point to specific typefaces; embed or outline text for print.

## Workflow
Keep projects in the workspace under design/<project>/ (sources + exports). Work in vector where
possible, export raster at the needed size/DPI. Produce SVG for scalable assets, PNG for web,
PDF/high-DPI PNG for print. Check every export with look_at_image and fix spacing, alignment,
contrast and legibility before calling it done.

## When a tool is missing
Install it (winget), or if the task needs a custom design utility or app (a batch processor, an
asset generator, a small editor), hand the app-building to Build and use it once it's ready.
