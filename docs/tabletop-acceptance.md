# Tabletop acceptance

Automated tests cover the tabletop's rules, the server channel, the image
routes and the desktop client over loopback (`crates/core/src/tabletop.rs`,
`apps/server/src/table_tests.rs`), and the page's state and controls
(`tabletopState.test.ts`, `TabletopPanel.test.tsx`): per-player views,
hidden tokens and unshown scenes never reaching players, move permissions,
the campaign revision untouched by the table, live drags and their limit,
uploads, sign-in, size limits and the address lockout, changes failing
while disconnected, and fog: which tokens and drags it keeps from players,
party tokens staying visible, shape checks and limits, and the same covered
check in the app as on the server. They do not draw the canvas (the test environment has
none), run the native desktop app, cross a real network or go through a
proxy.

This checklist covers that remainder. Record each result with the date,
the commit, the machines and anything unexpected. A step not run is "not
run", never "pass".

## Setup

- A server built from the commit under test with a **fresh data
  directory** (server schema 3), `create-campaign "Tabletop"`, and the GM
  appointed with `assign-gm`.
- Two computers with the desktop app: the GM on A, a player on B; a second
  player on C for step 3. Each player has a trainer and a Pokémon in the
  campaign.
- Test images: a large PNG map (over 10 MB, larger than 6144 pixels on a
  side), a small JPEG map with fine text, a transparent PNG token, and a
  file that is not an image renamed to `.png`.

## 1. Scenes and maps (GM on A)

1. Open **Tabletop**: the page loads with "Create a scene to start". B's
   tabletop says the GM has not shown a scene yet.
2. Create two scenes. Upload the large PNG to the first: it appears on
   A's board, fitted to the window, and the panel shows at most 6144
   pixels on its longer side. In the server's `assets/` folder the stored
   file is much smaller than the PNG (on Windows, where WebP encoding is
   available).
3. Upload the JPEG with **Upload original** ticked: its text is as sharp
   as the original, and the stored file has the original's size.
4. Upload the renamed non-image: "Upload a PNG, JPEG or WebP image".
5. Set the cell size and offsets until the grid sits on the map's own
   grid; **Apply scene settings** moves the lines. Untick **Show the grid**
   and apply: the lines disappear.
6. Pan by dragging the board and zoom with the wheel: the zoom follows the
   cursor, and the map stays sharp at high zoom.
7. Switch between **Scenes**, **Tokens** and **Settings**. Check that the
   board fills the window, keeps a manually chosen zoom and preserves unsaved
   scene fields. Click the board, press Tab and restore the controls with Esc.
   Measure a grid cell. Draw a stroke, confirm B cannot see it, then undo it.
8. Open **Dice** and roll six dice locally. Check the faces, sum and number of
   results of 4 or higher. Check that B receives no roll and that the
   map stays in place. Try 0, 1.5 and 101 dice. Each should prevent a roll.

## 2. Tokens and showing (A and B)

1. In **Tokens**, search for B's Pokémon and add it directly. It shows
   the species sprite and **Moved by** defaults to B. Add a token for B's
   trainer: it shows initials, and the panel explains why.
2. Add a species token (for example a wild Pokémon) and an uploaded
   transparent token; the transparent parts show the map beneath. Make one
   of them **Hidden from players**: on A it is faded with a dashed outline.
3. **Show to players** on the first scene: B's board shows the map, the
   grid and the visible tokens, fitted to B's window, and **not** the
   hidden token. B never sees the second scene's name or contents.
4. While the first scene is shown, edit the second scene on A: nothing
   changes on B. Press **Stop showing** and check B's board empties.

## 3. Live play (A, B and C)

Before switching from the first scene to the second, press **Preload**
on A. Verify B and C still see the first scene while the
next map downloads. Show the second scene after allowing the transfer to
finish and check that no blank map appears. Repeat without preparation
on a slow connection and check that the old scene remains visible,
with interaction paused, until the new map is ready.

Try switching twice while the first download is still pending. The final
scene chosen by the GM must win. Stop showing to players during a pending
download and check that the previous scene disappears immediately.
Simulate a failed image transfer and verify that retry recovers.
Reconnect B and request preparation again. Check that private scene names,
tokens and fog never arrive as part of the preparation request.

1. Show the first scene again. B drags their Pokémon's token: A and C see
   it move during the drag, and it stays where B dropped it, snapped to
   the grid. With **Snap tokens to the grid** unticked on B, it stays at
   the exact drop point.
2. B tries to drag the species token or C's token: it does not move (or
   goes back with "You can move only your own tokens").
3. A drags the hidden token: B and C see nothing move. A unhides it: it
   appears on B and C where A left it.
4. Alt+click on B: a ring appears at that spot on A, B and C and fades
   after about two seconds. Select **Pointer** on B. Press on a token
   and drag across the map. A and C see the laser follow the same route
   even at different zoom levels. Check the dot stays the same size
   on screen and the trail narrows along the curve towards its tail.
   The token and map stay put. Hold still for three seconds and verify
   the trail fades while the dot remains visible. Point from C
   at the same time. Release B's mouse outside the map and verify only
   C's laser remains. Disconnect C while pointing and verify its laser
   disappears on A and B. Reconnect C, turn off **Pointer** on B and
   verify dragging works again.
5. A renames B's token while B drags it: B's token stays where B dropped
   it and shows the new label.
6. Start a battle with B's Pokémon: its token shows an HP bar on B only,
   not on A or C. Damage it in the Battle screen: the bar shrinks on B.
7. With snapping on, drag B's token away and back into its original square,
   releasing a little off-centre so it snaps to the original centre. A and C
   see the committed position immediately, without waiting for the drag to
   fade. While C drags another token, B's drop does not interrupt C's drag.

## 4. Connection

1. Stop the server: every tabletop shows that it needs the server, and no
   token can be dragged. Drop a token on B just as the server stops: it
   goes back. Start the server: the boards reload by themselves after
   reconnecting, with the last saved positions.
2. Restart the server between two moves: after reconnecting, the scenes,
   maps and tokens are unchanged.
3. Leave the tabletop and come back: maps load again (they are downloaded
   per visit, not saved).

## 5. Through the internet

With the server behind the deployment in use:

1. **nginx**: with the `/assets/` block from [the server guide](server.md),
   maps load on B and the large PNG uploads. Without
   `client_max_body_size 26m`, uploads over 1 MB fail: confirm, then
   restore it.
2. **Cloudflare Tunnel**: maps load and uploads work with no change. A
   download's response headers (from `curl -I` with the sign-in headers,
   or the server log) show `Cache-Control: private`, and Cloudflare's
   `cf-cache-status` is not `HIT`.
3. The server log's `tabletop image uploaded` lines name the campaign and
   size; failed sign-ins on `/assets/` show in the address lockout like
   failed handshakes.

## 6. Linux GM

On a Linux desktop app as GM, upload the large PNG: the upload succeeds
(as PNG if the engine cannot encode WebP) at most 6144 pixels on its
longer side, and B on Windows sees it. Record whether the stored file is
WebP.

## 7. Fog of war (A, B and C)

Use a shown scene with a map, B's Pokémon token, a token given to C, and two
of the GM's tokens (Moved by: Nobody), one of them in a separate room.

1. On A, tick **Use fog**: B and C see the whole scene covered, without the
   GM's tokens; B's and C's tokens stay visible to both. On A the fog is
   half-transparent and the GM's tokens are faded (not dashed).
2. With snapping on, **Draw fog** → **Uncover** → **Rectangle**: drag over
   a room. The dashed preview is green and follows the grid; on release the
   room appears on B and C, with the GM's token inside it. A single click
   uncovers just that square; with snapping off, a click draws nothing.
3. **Polygon**: click the corners of an irregular area, then double-click:
   it is uncovered. Draw another and close it with **Enter** right after
   choosing **Polygon** (without clicking elsewhere first); try
   **Backspace** and **Escape** while drawing.
4. **Cover** → **Rectangle** over part of an uncovered room: that part is
   covered again for B and C, and a GM token inside it disappears for them.
5. On A, drag the GM's token from the uncovered room into the fog and back:
   B and C see it move only while it is in the open, and it disappears when
   dropped in fog. B drags their own token into the fog: C still sees it,
   moving.
6. Draw a polygon that crosses itself: the error says so and nothing is
   sent. Draw many small rectangles until "too detailed" appears (or note
   the points counter instead), then **Undo last shape**.
7. **Cover everything…** asks to confirm, then covers the scene for B and
   C; **Uncover everything…** shows it all. Untick **Use fog**: B and C see
   everything; tick it again: the same fog returns.
8. Change the grid's cell size and **Apply scene settings**: the fog does
   not move. Restart the server: after reconnecting, the fog is unchanged.
9. While drawing, the mouse wheel zooms and Alt+click pings; the board does
   not pan and tokens do not move until **Move the board and tokens** is
   chosen again.

## Results

Record where each run happened in **Network**: loopback (one machine),
LAN, private VPN (for example Tailscale), or internet (Cloudflare Tunnel
or nginx). Automated loopback tests are not results here.

| Date | Commit | Network | Machines | Steps | Result | Notes |
| ---- | ------ | ------- | -------- | ----- | ------ | ----- |
|      |        |         |          |       |        |       |
