# #524 Touch gesture drag on navigation gizmo not working

1. **The problem.** On a phone a finger dragged on the view ball (bottom right of the view) did
   nothing, where a mouse dragged there turns the view.
2. **Does it fit.** Yes: the same action should work the same with a finger as with a mouse.
3. **The way.** A finger's drag is given a role by what it landed on (`gestures::swipe_role`).
   The ball is a UI node over the view, so its role was "scroll what is under it", which is
   nothing. A finger that lands on the ball is now the left button, as on a manipulator's
   arrow or the assembly's triad, and the ball's own drag turns the view. A tap on a knob
   still picks its view.

Test: `scenarios/gestures_touch.ron`, a finger dragged a quarter of the ball's width and the
view's azimuth checked.
