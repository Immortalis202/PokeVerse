# Tabletop

A shared map for a campaign's online session. The GM loads a map and
tokens, and every player connected to the campaign sees them move live.
The map is visual only: fights still run in the Battle screen, and a
token linked to a Pokémon in the current battle shows its HP to whoever
may see it there.

The tabletop is **online only**. It needs the server; nothing of it is
saved on your computer, and it does not appear in a saved campaign viewed
offline. Design and implementation notes: [virtual tabletop
plan](VIRTUAL-TABLETOP.md).

## For the GM

Open a campaign, then **Tabletop** in the navigation rail.

1. **Create a scene.** Type a name under **Scenes** and press **Create**.
   Scenes are private until you show one: prepare as many as you like (at
   most 20 per campaign).
2. **Upload a map.** Under **Map**, choose a PNG, JPEG or WebP image. The
   app shrinks it to at most 6144 pixels on its longer side and converts it
   to WebP before uploading, which usually turns a large PNG into a few
   megabytes. Tick **Upload original** first for maps whose fine text the
   conversion would soften; the server still refuses images over 25 MB or
   6144 pixels per side. Without a map the scene is a blank board.
3. **Line up the grid.** Set **Cell size** to the size of one square of the
   map's own grid, in the map's pixels, and **Offset X / Y** to move the
   grid until its lines sit on the map's. Untick **Show the grid** to hide
   it. Press **Apply scene settings**.
4. **Add tokens.** Under **Add a token**, choose the picture:
   - **A campaign character**: a Pokémon shows its species sprite; a
     trainer shows initials, because trainer portraits stay on their
     owner's computer. The token belongs to the character's owner unless
     you choose otherwise.
   - **A Pokémon species** from the catalog, for wild Pokémon or NPCs.
   - **An uploaded image**, prepared like a map.

   Set the label, the size in grid cells (1 to 6), who may move it
   (**Moved by**) and whether it is **Hidden from players**. New tokens
   appear in the middle of the map; drag them into place. At most 200
   tokens per scene.

5. **Show the scene.** **Show to players** puts the scene on every
   player's board; **Stop showing to players** takes it away. Only one
   scene is shown at a time. You can keep editing other scenes while one
   is shown: choose them in the list.

Click a token to edit or remove it. Hidden tokens are drawn faded with a
dashed outline on your board and do not exist on players' boards: the
server never sends them. You can move any token, in any scene.

Each campaign stores at most 500 MB of images. Uploading the same image
twice stores it once.

## For players

Open the campaign, then **Tabletop**. You see the scene your GM shows, or
a note that none is shown yet.

- Drag your own tokens: the ones the GM gave you, and those of your
  characters. Other players see the token move as you drag it.
- Tokens snap to the grid when dropped; untick **Snap tokens to the grid**
  to place them freely.
- **Alt+click** the board to ping a spot for everyone.
- Your Pokémon's tokens show an HP bar during a battle; other players'
  Pokémon do not, as in the Battle screen.

## Everyone

- Drag the empty board to move around and scroll to zoom. A newly shown
  scene starts fitted to the window.
- If a change is refused (for example a token that is not yours), the
  token goes back and the reason is shown.
- If the connection drops, the tabletop says so and changes are disabled.
  It reloads by itself when the app reconnects; moves made during the
  outage are not kept.

## Troubleshooting

| Symptom                                       | Cause and fix                                                                                                                                                                                                                 |
| --------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tokens and scenes work, but maps never appear | Images travel over HTTP at `/assets/`, beside the WebSocket. Behind nginx, the site needs the `/assets/` block from [the server guide](server.md#internet-deployment-nginx--lets-encrypt). Cloudflare Tunnel needs no change. |
| Uploads fail behind nginx, even small ones    | nginx accepts 1 MB request bodies by default: the `/assets/` block needs `client_max_body_size 26m`.                                                                                                                          |
| "Upload a PNG, JPEG or WebP image"            | The file is another format, or damaged. Save it as PNG, JPEG or WebP.                                                                                                                                                         |
| "An image is at most 6144 pixels per side"    | Only with **Upload original**: untick it to let the app shrink the image.                                                                                                                                                     |
| "This campaign's images would exceed 500 MB"  | The campaign's image allowance is used up. Unused images are not deleted yet; ask the server's administrator.                                                                                                                 |
| A Linux GM's maps stay large                  | The Linux app's web engine may not encode WebP. The app then uploads the original, or a shrunk PNG when the image had to shrink. Use a Windows machine to upload, or convert maps to WebP or JPEG beforehand.                 |
| A player cannot move a token                  | Only the GM and the token's owner move it, only in the shown scene, and never while it is hidden. Check **Moved by** on the token.                                                                                            |

## Limits

| What                 | Limit                       |
| -------------------- | --------------------------- |
| Scenes per campaign  | 20                          |
| Tokens per scene     | 200                         |
| Image upload         | 25 MB, 6144 pixels per side |
| Images per campaign  | 500 MB                      |
| Token size           | 1 to 6 grid cells           |
| Grid cell            | 8 to 1024 map pixels        |
| Live drags and pings | 30 per second per player    |

Not yet: fog of war, a distance ruler, drawing and notes, deleting unused
images, and shared trainer portraits.
