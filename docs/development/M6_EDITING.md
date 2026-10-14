# M6 editing on the feature branch

The M6 feature branch is under qualification. This guide describes its local controls;
it is not a release or universal device-support claim. Check
[current status](../implementation/MILESTONE_6_STATUS.md) before deployment.

Select a video, image, title or caption in the timeline and open Properties.
Brightness and contrast range from −100 to 100, saturation from 0 to 200, and blur
from 0 to 24 sequence pixels. Each control has an enable checkbox and Reset button.
Warm, Cool, Mono and Vivid presets have an intensity from 0 to 100. Presets run before
manual adjustments. Disabled values remain saved and can be enabled again.

Reset visual effects to original removes the selected clip's visual processing and
fades. Trims, placement, transforms, text and audio settings remain editable. Attached
transitions have their own removal control. Undo and Redo apply to these edits.

Add a fade-in or fade-out by entering its duration in timeline frames. Fades change
visual opacity and reveal lower layers. Splitting or trimming preserves the original
fade phase. Use Re-anchor to intentionally move a retained fade to the new clip edge.
If its retained duration exceeds the shortened clip, the inspector shows the shorter
duration that reanchoring will use. The retained ramp changes only when you apply it.
Overlapping fade ramps or a fade intersecting an enabled transition are rejected.

To add a transition, select the earlier of two adjacent clips on the same visual
track, choose Crossfade, Dissolve or Fade to black, enter a duration and Add transition.
The window centers on the existing cut: `floor(duration/2)` frames before the cut and
the remaining frames after it. Nothing ripples or shifts. Crossfade and smooth
dissolve require real source handles beyond video trims; fade to black uses the
ordinary visible source spans and reaches black exactly at the cut. Gaps and ordinary
same-track clip overlaps do not create transitions. Higher tracks remain above a pair.

Select the transition strip/cut marker to change its kind, duration or enabled state,
or remove it. Disabling either endpoint makes its retained transition inactive.
Track locks apply. Moves or trims that invalidate adjacency or source handles fail
with an explanation; remove the edge explicitly before making that edit.

Effects preview quality is a session preference. Auto measures the actual composition
at 540, 360 and 240 short-edge grids and picks a passing tier. The selected dimensions
and any source-detail cap are shown. Quality selects 540; Performance selects 240.
These are approximate spatial previews: blur scales with the grid and small radii can
round to zero. Full-quality still inspection uses the sequence grid and original
sources. Playing again returns from full inspection to Auto. First Auto calibration
can take several seconds; audio starts only after preparation.

Export keeps the chosen full output dimensions, 30 FPS, original source pixels and
unchanged project effect values. Approximate playback is not final pixel inspection.
Effects currently require worker Canvas2D, MessageChannel and supported native codecs;
full effect grids are bounded to 1920 pixels per axis and 2,073,600 pixels. Explicit
errors provide repair guidance. Disabled/neutral pixel effects keep the existing
M4/M5 rendering path. Two video and four static contributions are supported, including
transition handles. Audio keeps its existing independent volume/mute/fade behavior.

Opening a valid version-1 or version-2 project migrates it to version 3 in memory.
Opening alone does not save over the old snapshot. Explicit save or an ordinary edit
saves version 3; older app versions cannot open that saved document. Keep a manifest
backup when sharing with an older installation. Original media files are preserved.
