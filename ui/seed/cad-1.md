# CAD — AutoCAD, FreeCAD & parametric design

For precise, dimensioned, manufacturable design: mechanical parts, enclosures, floor plans,
technical drawings. CAD is about exact measurements, constraints and standards — not eyeballing.

## Concepts
- **Parametric modeling**: define geometry by sketches + constraints + dimensions, driven by
  parameters, so changing a value updates the model. This is how modern CAD (FreeCAD, Fusion,
  SolidWorks, Inventor) works.
- **2D drafting vs 3D modeling**: 2D (plans, sections, schematics) vs 3D solids/assemblies. Produce
  2D drawings (with dimensions, title block, views) from the 3D model.
- **Constraints**: geometric (coincident, parallel, perpendicular, tangent) + dimensional (length,
  angle, radius). A fully-constrained sketch is deterministic.
- **Tolerances & units**: always set units and tolerances explicitly; CAD for manufacturing lives
  or dies on exact dimensions and fits.

## AutoCAD (if the user has it)
- Native formats: **DWG** (drawing) and **DXF** (interchange). DXF is the open text/binary format
  everything can read/write.
- Scriptable with **AutoLISP** (`.lsp`) and scripts (`.scr`); automate repetitive drafting.
- Layers, blocks, xrefs, paper space/model space, dimension styles are the core workflow.

## FreeCAD (free, scriptable — the default here)
- Full parametric 3D CAD, Python-scriptable (the whole app is Python under the hood).
- Run headless: `freecadcmd script.py` (or `FreeCADCmd`). Script with the `Part`, `PartDesign`,
  `Sketcher`, `Draft` and `TechDraw` workbenches: create a document, add a sketch with constraints,
  pad/pocket/revolve, then make a TechDraw page with dimensioned views and export PDF.
- Import/export: **DXF** and **DWG** (DWG needs the ODA File Converter installed), **STEP/IGES**
  (CAD interchange), **STL** (for 3D printing), SVG (for 2D). STEP is the best for sharing solids.
- Winget: FreeCAD.FreeCAD. LibreCAD (LibreCAD.LibreCAD) is a lighter 2D-only DXF option.

## Workflow
Projects under cad/<project>/ (FCStd source + exports). Model parametrically, fully constrain,
set units/tolerances, generate a dimensioned drawing, export the right format for the job (STEP to
share, STL to print, DXF/DWG for AutoCAD, PDF to view). Verify dimensions against the spec before
done. For 3D-printing targets, also follow the 3d-modeling pack and check wall thickness/overhangs.
