# 537: Search tools is on its own toolbar (above a single toolbar)

1. **The problem.** With the toolbar style "Buttons" (icons only, no tabs) the "Search tools…"
   box sat alone in a row above the toolbar: a row for one control.
2. **Does it fit.** Yes. It is a regression: until b5862c2 (toolbar tabs dragged, renamed) the
   box was at the toolbar's right end. That commit moved it into the tabs' row for both styles,
   and without labels the tabs are hidden, so only the box was left there.
3. **The way.** Without labels the box is in the toolbar again, at its right end (as before the
   tabs). With labels nothing changes: it is a tab at the end of the tabs' row. Changing the
   style in Preferences moves it at once.

Test: `scenarios/toolbar_labels.ron` checks `inside search-tools toolbar` (buttons, at the start
and after switching back) and `inside search-tools toolbar-tab-row` (labels); the query is new
in `cadrs_app::script`. Before and after: `issues/537/fix/`.

No screenshots: the session that did this had no GPU.

`scenarios/gestures_assembly.ron` places a part by a tap and drags it by a finger, and checks
where it lands to a micron. Those places are whole pixels of the view, and the view is a row
taller now that an Assembly's toolbar (buttons only) has no row over it, so they moved by part
of a pixel (0.25 mm): the part still lands under the tap, goes 20 mm with the finger, and the
view still turns to 58°. Its numbers are the new ones.
