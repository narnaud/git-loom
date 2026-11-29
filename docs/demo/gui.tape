# Played by gui.sh on the window, on the repository `setup.sh gui` makes.
#
# A step points at `x,y` of the window, or at what it names, `+x,y` from
# there at need: text:<what a button or a line reads>, the topmost,
# has:<part of it>, menu:<entry of the open menu or list>; card:<subject>,
# fold:<subject or branch> (its chevron), tag:<branch>, chip:<file of an
# open card>, file:<local file>.
# `idle` waits for the command to end, `prompt` for its dialog, `reread` for
# the window to read the repository again; `sh` runs out of the video.

wait 600
caption Every branch at once, on one integration line
wait 2400

# ── Read a commit, its files, a local change ──
caption Click a commit, a branch or a file to read its diff
click card:Add search endpoint
wait 1600
click fold:Add search endpoint
wait 1400
click file:routes.py
wait 2000

# ── Move a commit to the branch it belongs to ──
caption Drag a commit to the branch it belongs to
press card:Load the theme script
move tag:dark-mode
wait 1000
release
idle 1400

# ── Amend a commit with a local change ──
caption Drop a change on the commit it fixes
press file:README.md
move card:Add search endpoint
wait 1000
release
idle 1000
click fold:Add search endpoint
wait 900
click chip:README.md
wait 2200

# ── Scroll the diff of a branch ──
caption A file's name stays on top as its lines scroll
click tag:feature-search
wait 1200
wheel 900,420 -160
wheel 900,420 -220
wait 1600

# ── A branch of its own for the next commit ──
caption Start a branch on the trunk
click text:New branch…
wait 500
type validation
wait 600
click text:Create
idle 1000

# ── Commit one hunk of two ──
caption Commit only the hunks you pick
click text:Hunks…
idle 1000
click has:.strip()))
wait 1100
click text:Commit 1 hunk…
wait 600
type Validate task titles
wait 500
click text:integration (loose commit)
wait 600
click menu:validation
wait 600
click text:Commit
idle 1400

# ── Absorb what is left ──
caption Absorb sends a change to the commit that wrote its lines
click text:Absorb all
prompt
wait 2000
click text:Yes
idle 1400

# ── The menu of a commit ──
caption Everything else is a right click away
rclick card:log theme changes
wait 1400
click menu:Drop
prompt
wait 1300
click text:Yes
idle 1400

# ── An update that conflicts ──
caption Update takes what is new upstream
click text:Update
idle 400
caption A conflict pauses the update here, on the file to fix
move has:<<<<<<<
wait 3000
caption Fix it in your editor: the window follows
sh "$DEMO/scene.sh" resolve-style
reread
wait 2400
caption Stage it, then continue
click text:Stage
wait 1400
click text:Continue
idle 1800

# ── Push ──
caption Push a branch once it is ready
rclick tag:feature-search
wait 1200
click menu:Push
idle 1800

# ── The log ──
caption Every action is a plain loom command
click text:Log
wait 3000
wheel 600,340 -150
wait 300
wheel 600,340 -150
wait 3200
caption
key esc
wait 900

# ── Built with Slint ──
click text:About
wait 4000
