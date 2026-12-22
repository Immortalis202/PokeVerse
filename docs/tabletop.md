# Tabletop

A shared map for a campaign's online session. The GM loads a map and
tokens, and every player connected to the campaign sees them move live.
The map is visual only: fights still run in the Battle screen, and a
token linked to a Pokémon in the current battle shows its HP to whoever
may see it there.

The tabletop is **online only**. The server stores scenes and images.
Folder organization is local. Design and implementation notes: [virtual tabletop
plan](VIRTUAL-TABLETOP.md).

The map fills the window. Click **P** to return to the previous workspace page.
The top left shows the scene name. **Preview** means the GM is looking at a
different scene from the one shown to players. The circles at the top right
show connected room members, refreshed every 15 seconds. Hover for names.
Use **Fit map** at the bottom right to restore the view after panning or zooming.

In **Scene settings**, **Duplicate scene** creates a private copy with its map, fog and tokens. **Copy party from** copies visible tokens linked to player-owned active characters into the selected scene, leaving the source unchanged. Characters already present are skipped. The formation moves together to fit the destination, and the request is refused if it cannot fit.

Client and server must both use protocol 128.

## For the GM

Open a campaign, then **Tabletop** in the navigation rail.

1. **Create a scene.** Type a name under **Scenes** and press **Create**.
   Scenes are private until you show one: prepare as many as you like (at
   most 20 per campaign).
2. **Upload a map.** Expand **Scene settings** and choose a PNG, JPEG
   or WebP image under **Map**. The
   app shrinks it to at most 6144 pixels on its longer side and converts it
   to WebP before uploading, which usually turns a large PNG into a few
   megabytes. Tick **Upload original** first for maps whose fine text the
   conversion would soften; the server still refuses images over 25 MB or
   6144 pixels per side. Without a map the scene is a blank board.
3. **Line up the grid.** Set **Cell size** to the size of one square of the
   map's own grid, in the map's pixels, and **Offset X / Y** to move the
   grid until its lines sit on the map's. Untick **Show the grid** to hide
   it. Press **Apply scene settings**.
4. **Add tokens.** Open **Tokens** in the bottom dock. Search for
   a campaign character and use **Add** beside the result to place it
   immediately. This creates a visible one-cell token controlled by the
   character's owner. To start hidden or change those defaults, use the
   **Species, image and token options** section below the search results
   and choose the picture:
   - **A campaign character**: a Pokémon shows its species sprite; a
     trainer shows initials; the tabletop does not load trainer portraits.
     The token belongs to the character's owner unless
     you choose otherwise.
   - **A Pokémon species** from the catalog, for wild Pokémon or NPCs.
   - **An uploaded image**, prepared like a map.

   Set the label, the size in grid cells (1 to 6), who may move it
   (**Moved by**) and whether it is **Hidden from players**. New tokens
   appear near the middle of the map. With snapping on, the app looks for
   a free grid position near the middle; if it cannot find one, it uses
   the snapped center. With snapping off, it uses the center. Drag tokens
   into place. At most 200 tokens per scene.

5. **Prepare the next map.** Select the next scene and press **Preload**.
   This sends its map image to connected players in the
   background. The image is available on their computers before the
   scene is shown, so use this only for maps you are ready to share.
   Scene names, tokens and fog stay private. Allow time for the download.
   The GM sees each connected player's readiness or error; press Preload
   again to retry. The server repeats the request when a player opens or
   reconnects to the tabletop. Presence can take a short time to update.

6. **Show the scene.** **Show to players** puts the scene on every
   player's board. **Stop showing** takes it away. Only one
   scene is shown at a time. You can keep editing other scenes while one
   is shown: choose them in the list.

When switching, the previous scene is hidden while the new map downloads
and decodes, and interaction pauses during that wait. A map that remains
in the prepared cache appears immediately. The first map still needs to
download. Map preparation uses a limited memory cache, so older maps may
need to download again.

### Organize scenes by city

Under **Scenes**, expand **New folder**, enter a name such as **Pewter City** and choose
**Create folder**. New scenes start in **Unfiled**. Drag the gym and museum
onto **Pewter City**, or open the **…** menu on each scene and choose
**Pewter City** under **Move to**. Expand the folder to see its scenes. Select a
scene to preview it. Moving scenes and collapsing folders leave the scene
shown to players unchanged.

Use the folder's **…** menu to rename or delete it. Deleting a folder returns its
scenes to **Unfiled** and keeps their maps and tokens. Folder organization
is saved on this device for your GM account and campaign. It stays out
of the server's campaign backup and does not sync to another computer.

### Edit tokens

Use **Select** and click a token to open its floating editor. Hidden tokens are drawn faded with a
dashed outline on your board and do not exist on players' boards: the
server never sends them. You can move any token, in any scene.

Outside drawing mode, choose **Undo token action** on the right to reverse the latest eligible GM move or
deletion in the selected scene. Each scene keeps up to 20 actions in
server memory. Restarting the server clears this history. A player moving
their token or a GM editing it clears older undo entries for that token.

### Free campaign image space

Open **Settings → Image storage** to check the campaign allowance (500 MiB
by default). Preview unused images, tick individual files or **Select all
unused**, then choose **Remove selected** and confirm. Removal is permanent.
Only the GM can do this. The same image counts once per campaign.

Maps and tokens in any scene, including private scenes and hidden tokens,
and images needed to undo a deletion are protected. New uploads have a
60-second grace period. Use **Refresh storage** to check again. The server
rechecks the selection before removal. A file used by another campaign
stays on disk even when this campaign gets its space back.

## For players

Open the campaign, then **Tabletop**. You see the scene your GM shows, or
a note that none is shown yet.

- Drag your own tokens: the ones the GM gave you, and those of your
  characters. Other players see the token move as you drag it.
- Open **Settings** and untick **Snap tokens to the grid**
  to place them freely.
- **Alt+click** the board to ping a spot for everyone.
- Your Pokémon's tokens show an HP bar during a battle; other players'
  Pokémon do not, as in the Battle screen.

## Everyone

- Click the board, then press **Tab** to hide the floating controls.
  Press **Esc** to restore them. Inside forms, Tab still moves between fields.
- **Pan** drags the map even over tokens. **Select** moves tokens and
  still lets you pan by dragging the background.
- With **Measure**, drag between two points to see the distance in grid
  cells. **Draw** adds local freehand strokes to the current scene. Use
  **Undo drawing** or **Clear drawings** while Draw is selected. Measurements
  and drawings stay on your device and disappear when you leave the board.
- Select **Pointer**, hold the primary mouse button and drag across the
  map or a token. Everyone viewing the scene sees a lilac dot with a
  tapered trail. Hold still and the trail fades away, leaving the dot
  where you're pointing. Release to hide the laser, then
  select **Pointer** again to return to moving tokens.
  Use **Alt+click** for a single ping that fades on its own.
- Open **Dice**, choose 1 to 100 six-sided dice and press **Roll locally**
  for a private roll or **Roll for everyone** for a server roll. Connected
  users with the tabletop open see the same faces and count of successes
  (4 or higher). The Dice button flags unread results. Each open tabletop
  keeps the latest 20 shared rolls. If a shared roll is not confirmed, use
  Retry same roll after reconnecting. The running server remembers the last
  1,024 requests per campaign to avoid rolling twice. A server restart or
  eviction clears that protection, so a retry may then produce a new roll.
  Neither option spends a battle action
  or adds an entry to the campaign log.
- Drag the empty board to move around and scroll to zoom. A newly shown
  scene starts fitted to the window.
- If a change is refused (for example a token that is not yours), the
  token goes back and the reason is shown.
- If the connection drops, the tabletop says so and changes are disabled.
  It reloads by itself when the app reconnects; moves made during the
  outage are not kept.

## Fog of war

Fog covers the parts of a scene players have not discovered yet. Turn it
on per scene with **Use fog** under **Fog controls** on the right. The whole
scene is then covered for players, and you uncover what they find.

What fog hides:

- **Tokens, for real.** A token whose centre is under fog does not reach
  players at all, like a hidden token, and neither do its drags: a monster
  moving through the dark is never seen moving. The tokens of players'
  characters, and any token given to a player, stay visible to every player
  even in fog: the party knows where its members are.
- **The map, on screen only.** Players' apps download the whole map image
  and draw the fog over it, so someone digging into the app could see the
  whole map. Keep secrets you must protect off the map image.
- Pings are never hidden.

On your board the fog is half-transparent, so you always see the map and
every token. Tokens players cannot see because of fog are drawn faded;
hidden tokens are faded with a dashed outline.

### Drawing fog

1. Tick **Use fog**, then choose **Draw fog**. While drawing, the board
   does not pan and tokens do not move; the mouse wheel still zooms. Choose
   **Move the board and tokens** to go back.
2. Choose **Uncover** or **Cover**, and a shape:
   - **Rectangle**: drag on the board. With **Snap tokens to the grid** on,
     it grows to the grid's lines, at least one square, and a single click
     takes just the square clicked: the quickest way to open a room square
     by square.
   - **Polygon**: click each corner (on grid intersections when snapping),
     then double-click or press **Enter** to close it. **Backspace** removes
     the last corner and **Escape** starts again. Use it for caves and odd
     rooms. A polygon must not cross itself.

   The shape being drawn shows dashed: green to uncover, red to cover.

3. Shapes apply in order, and a later one wins where they overlap: cover a
   corner of an uncovered room again with a small **Cover** shape.
4. **Undo last shape** removes the latest one. **Cover everything…** and
   **Uncover everything…** remove every shape (each asks you to confirm),
   leaving the scene all covered or all uncovered.

Turning **Use fog** off shows everything to players and keeps your shapes:
turn it back on to restore the same fog. Fog stays as drawn when you change
the grid or apply other scene settings.

## Troubleshooting

| Symptom                                       | Cause and fix                                                                                                                                                                                                                 |
| --------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tokens and scenes work, but maps never appear | Images travel over HTTP at `/assets/`, beside the WebSocket. Behind nginx, the site needs the `/assets/` block from [the server guide](server.md#internet-deployment-nginx--lets-encrypt). Cloudflare Tunnel needs no change. |
| Uploads fail behind nginx, even small ones    | nginx accepts 1 MB request bodies by default: the `/assets/` block needs `client_max_body_size 26m`.                                                                                                                          |
| "Upload a PNG, JPEG or WebP image"            | The file is another format, or damaged. Save it as PNG, JPEG or WebP.                                                                                                                                                         |
| "An image is at most 6144 pixels per side"    | Only with **Upload original**: untick it to let the app shrink the image.                                                                                                                                                     |
| "This campaign's images would exceed 500 MB"  | Open **Controls → Image storage** to review and remove unused uploads.                                                                                                                                                        |
| A Linux GM's maps stay large                  | The Linux app's web engine may not encode WebP. The app then uploads the original, or a shrunk PNG when the image had to shrink. Use a Windows machine to upload, or convert maps to WebP or JPEG beforehand.                 |
| A player cannot move a token                  | Only the GM and the token's owner move it, only in the shown scene, and never while it is hidden. Check **Moved by** on the token.                                                                                            |
| "This scene's fog is too detailed"            | A scene holds at most 2,000 fog corners in all (the panel shows how many are used). **Undo last shape**, or **Cover everything…** and draw fewer, larger shapes.                                                              |
| "A fog shape must not cross itself"           | A polygon's edges crossed or touched. Press **Escape** and click the corners in order around the area.                                                                                                                        |
| A player's token shows inside the fog         | By design: tokens belonging to players stay visible to the whole party. Give it to nobody (**Moved by**: Nobody) to hide it in fog.                                                                                           |
| Fog tools are missing                         | They appear once **Use fog** is ticked for the scene on your board, and are off while disconnected.                                                                                                                           |

## Limits

| What                 | Limit                       |
| -------------------- | --------------------------- |
| Scenes per campaign  | 20                          |
| Tokens per scene     | 200                         |
| Image upload         | 25 MB, 6144 pixels per side |
| Images per campaign  | 500 MB                      |
| Token size           | 1 to 6 grid cells           |
| Grid cell            | 8 to 1024 map pixels        |
| Drags, pings, lasers | 30 per second per player    |
| Fog corners          | 2,000 per scene in all      |
| Fog shape            | 3 to 64 corners             |

Future tools include a fog brush, line of sight and lighting, shared
annotations and trainer portraits on tokens.
