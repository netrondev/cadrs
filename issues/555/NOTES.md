# #555 Title blocks: editable lines, any property

1. **The problem.** A title block can't be made to say what a shop's own block says: only the
   drawn/checked/approved fields and the company were typed, the rest was fixed, and a custom
   property could not be shown at all. So a template of one's own was only a paper size.
2. **Does it fit.** Yes: made for manufacture, and what people know from other CAD tools.
3. **The way.** The layout stays cadrs's own; what each cell says is the drawing's:
   - every cell's text and caption, and the tolerance note, are edited in Sheet properties;
   - text reads properties in braces: `{Part number}`, `{Sheet scale}`, or a custom property by
     its name (`{Finish}`). By name, not id, so a template works in any document;
   - **Save as template** keeps the title block with the sheet's size, units and projection in
     My templates; a drawing made from it starts with that block.

Left out: moving, adding or removing cells (a layout editor is a larger piece and a decision
about what a template file is); custom properties in a note's Insert property menu.
