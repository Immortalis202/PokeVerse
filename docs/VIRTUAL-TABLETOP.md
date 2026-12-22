# Virtual tabletop

A shared map for a campaign's online session: the GM loads a map and
tokens, and every player connected to the campaign sees them move live,
as in Owlbear Rodeo or Roll20. This document is the plan of record for
branch `feat/virtual-tabletop`; each step records its outcome here.

## Decisions

| Topic           | Decision                                                                                                                                                                                               |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Rules           | The map is visual only. Fights stay in the existing battle screen; a token linked to a combatant shows its HP.                                                                                         |
| State           | The table is separate from the campaign: its own state, revision, messages and save. Token moves never change the campaign's revision or history, so they never make other commands fail with `stale`. |
| Live updates    | Drags and pings are relayed to the other players without being saved. Only the final position on drop is saved.                                                                                        |
| Privacy         | The server builds each player's view: hidden tokens, inactive scenes and (later) fogged tokens are never sent to players.                                                                              |
| Image transport | A new HTTP route on the server, not the WebSocket (which caps messages at 512 KiB). Uploads and downloads are checked with the device credential.                                                      |
| Image display   | The desktop app's Rust side downloads an image and returns its raw bytes over Tauri IPC (`tauri::ipc::Response`); the interface shows it from a `blob:` URL. The content security policy stays closed. |
| Caching         | Image URLs carry no file extension and responses send `Cache-Control: private`, so Cloudflare does not cache them.                                                                                     |
| Offline         | None: the tabletop is online only. The app keeps images in memory while the tabletop is open and saves nothing to disk.                                                                                |
| Storage         | Files in `<data-dir>/assets/<sha256>`, not SQLite, so backups stay small. Behind a small storage interface (`put`, `get`, `exists`) so an S3 store could replace it later.                             |
| Image prep      | The GM's app shrinks and converts images to WebP before upload (see below). The server stores the bytes it receives unchanged.                                                                         |
| Drawing         | `react-konva`.                                                                                                                                                                                         |
| Look            | Plain for now: functional controls in the workspace's existing styles, no custom design. Styling comes later.                                                                                          |
| Fog of war      | Required; built after phase 1.                                                                                                                                                                         |

### Defaults (easy to change)

- Players see only the active scene; the GM prepares other scenes privately.
- Players can only move tokens they own, in the active scene, and not hidden
  ones. They cannot add, change or remove tokens. The GM assigns tokens to
  players; a token linked to a sheet defaults to that sheet's owner.
- Only the GM uploads images. Everyone can ping.
- Limits: 25 MB and 6144 px per side per uploaded image, 20 scenes, 200
  tokens per scene, 500 MB of images per campaign.
- Images stay registered until the GM confirms removal in Image storage.

### Image preparation

Map files are already compressed formats; the server never decodes them,
and every player's app decodes an image when it shows it. What saves space
is converting the image once, on the GM's machine, before upload:

1. The GM picks an image (PNG, JPEG or WebP).
2. The GM's app shrinks it so its longer side is at most 6144 px, keeping
   its proportions. A larger image would cost every player a lot of memory
   to display (an 8192×8192 map takes about 256 MB decoded).
3. It converts the result to WebP at high quality (about 0.85–0.9), keeping
   transparency for tokens, with the browser engine's own canvas encoder
   (`OffscreenCanvas.convertToBlob`). No extra library and no server load.
4. If the WebP is not smaller than the original, the original is uploaded
   instead.
5. **Upload original** skips steps 2–3, for maps with fine text that the
   conversion would soften; the server's limits still apply.

The server checks only the image's header (format and dimensions), stores
the file under its hash and serves it unchanged. A 20 MB PNG map often
becomes 1–3 MB.

## Phase 1 steps

| Step               | Contents                                                                                                                                                                                                                                                             | Effort    |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------- |
| 1. Model           | `crates/core/src/tabletop.rs`: tables, scenes, tokens, saved operations (`TableOp`) and live operations (`LiveOp`), permissions, per-player views, limits. Unit tests.                                                                                               | 1.5 d     |
| 2. Server channel  | `tabletops` table with a schema upgrade; table held per campaign and saved on every saved operation; `RoomTable` / `Table` / `TableLive` / `TableError` messages; live messages capped per player. Tests.                                                            | 2 d       |
| 3. Image route     | `POST /assets/<campaign>` (GM) and `GET /assets/<campaign>/<hash>` (members); header check, size and storage limits, file storage interface; nginx and Cloudflare notes in the server guide.                                                                         | 1.5 d     |
| 4. Desktop Rust    | `reqwest` in `crates/client`; Tauri commands `table_upload`, `table_image` (raw bytes) and `table_send`; table messages through the existing `room-message` event.                                                                                                   | 1 d       |
| 5. Interface       | Tabletop page with map, grid and token layers; pan and zoom; live drag and save on drop; GM panel (scenes, map upload with image preparation, grid calibration, tokens, show/hide); pings; battle HP on tokens. Plain controls in existing styles, no custom design. | 2.5–3.5 d |
| 6. Docs and checks | User guide, manual test checklist, README.                                                                                                                                                                                                                           | 0.5 d     |

## Progress

### Step 1: model (done)

`crates/core/src/tabletop.rs`, pure Rust with no network, storage or
interface code, exported to TypeScript in `apps/desktop/src/bindings/`.

- `Tabletop` (own `revision`, `active_scene`, `scenes`), `Scene` (`settings`
  plus `tokens` in drawing order), `SceneSettings` (name, optional
  `MapImage` by hash and size, `Grid`), `Token` (`x`/`y` centre in map
  pixels plus `settings`) and `TokenSettings` (label, size, `TokenImage`,
  linked sheet, owner, hidden).
- A token's place is kept apart from its settings: only `MoveToken` changes
  it, so a GM editing a label never moves a token back after a player moved
  it.
- `apply` runs a saved operation and raises the table's revision by one.
  The server supplies new ids; `Context` carries the campaign's GM and its
  non-archived sheets with their owners.
- `authorize_live` checks drags and pings; `live_visible` decides which
  players receive one; `view_for` builds each player's view.
- Error codes: `permission`, `validation`, `missing`, `limit`.
- Image existence and the species id against the catalog are checked by
  the server in later steps.

Tests: 12 unit tests in the module (permissions, views, live filtering,
limits, invalid input, JSON shape); all 166 core tests pass.

### Step 2: server channel (done)

`apps/server/src/table.rs`, with the connection handling in `room.rs` and
protocol 117.

- **Storage.** `tabletops(campaign_id, data)` is part of the server's own
  schema (with accounts and devices), now version 3, in `campaigns.db`, so
  backups include it. Only the server's data directory is affected: the
  desktop app's databases are unchanged. A server data directory from an
  earlier build is refused; delete it and create the campaigns again
  (`create-campaign`, `assign-gm`).
- **Host.** Each campaign keeps its table in memory, loaded when the
  campaign opens and saved after every saved change. `apply_table` checks
  the change against the current GM and sheets, saves it and announces it;
  it never touches the campaign's revision, history or receipts. Lock order
  is always the store, then the table.
- **Messages.** Players send `{ request_id, table: TableOp }` and
  `{ live: LiveOp }`, and read their view with the `table` read. The server
  answers a saved change with the sender's new `Table` view, then
  `TableAccepted` or `TableFailed`; everyone else receives their own `Table`
  view. Drags and pings travel as `TableLive` to the players who may see
  them, never back to their sender; refused ones are dropped without an
  answer.
- **Initial view on request.** Instead of pushing the table after
  `Welcome`, the app asks for it with the `table` read when the tabletop
  opens (and after reconnecting). Players who never open the tabletop
  receive no table data on joining.
- **GM changes.** When the GM changes, every connection receives a fresh
  view.
- **Limits.** Saved changes share the command allowance (5 per second,
  bursts of 20). Live operations have their own: `live_per_second` 30,
  `live_burst` 60; excess ones are dropped.

Tests: 4 in `table_tests.rs` (per-player views and move permissions with the
campaign revision and history unchanged; hidden tokens, unshown scenes and
refused drags never reaching players; the table surviving a restart; live
limits apart from commands), and the administration test now also expects
the fresh view after appointing a GM. Workspace: 983 passed; the only failures are the 10 known
encounter-catalog ones. Frontend: 205 passed.

### Step 3: image route (done)

`apps/server/src/assets.rs`, routed in `room.rs`.

- **Routes.** `POST /assets/<campaign_id>` (the GM; the body is the image)
  and `GET /assets/<campaign_id>/<hash>` (members). Requests carry
  `Authorization: Bearer <credential>` and `X-PokeVerse-Player: <player_id>`,
  checked like the WebSocket's sign-in. Failed sign-ins count towards the
  address lockout. Errors are JSON `AppError`s with 401, 403, 404, 413, 422
  or 429.
- **Upload.** At most 25 MB (`Policy::max_image_bytes`). The server reads
  only the header with `imagesize`: PNG, JPEG or WebP, at most 6144 px per
  side. It hashes the bytes itself and answers
  `{ hash, format, size, width, height }`. Each campaign stores at most
  500 MB (`Policy::campaign_image_bytes`); the same image uploaded twice is
  stored and counted once.
- **Storage.** The `AssetStore` interface (`put`, `get`, `exists`) with
  `FileStore`: `<data-dir>/assets/<first two hash characters>/<hash>`,
  written aside and renamed. `table_assets` records which campaign may use
  which image; it is part of server schema 3, which has not left this
  branch, so creating a fresh dev data directory once is enough.
- **Download.** `Cache-Control: private, max-age=31536000, immutable`, the
  stored `Content-Type` and `X-Content-Type-Options: nosniff`.
- **Table checks.** A change referring to an image (a map, a token's upload)
  needs one uploaded to this campaign, and a map's size comes from the
  stored image, not from the app. A token's species must exist in the
  catalog.
- **Docs.** `docs/server.md`: the nginx `/assets/` block with
  `client_max_body_size 26m` (nginx accepts 1 MB by default), the Cloudflare
  note, and images in backups and moves: `assets/` is not in the database
  backups and is copied alongside them.

Tests: 5 more in `table_tests.rs` (upload, dedupe, download headers and
bytes, map size from the image; sign-in, membership and GM-only upload;
unreadable, oversized and over-limit uploads; table references to unknown
images or species; images after a restart; address lockout). Workspace:
988 passed; the only failures are the 10 known encounter-catalog ones.

### Step 4: desktop Rust (done)

`crates/client` and the Tauri shell; the interface only gets wrappers in
`api.ts`.

- **Table channel.** `Remote::table` (`TableSender`) sends saved changes
  (`change`, returning the request ID), drags and pings (`live`) and table
  reads (`refresh`) on the existing connection. Nothing waits for an
  answer: the server's `table`, `table_accepted`, `table_failed` and
  `table_live` messages reach the interface as `room-message` events. The
  server's `Table` reply carries no request ID, so a waiting read would
  never have been answered; this way replies and broadcast views take the
  same path. While disconnected, changes and reads fail at once with
  `disconnected` and live operations are dropped; messages queued before
  an outage are discarded on reconnecting. A failed table read reaches the
  interface as `read_failed`.
- **Images.** `upload_image` and `download_image` sign in with the device
  credential the WebSocket uses (the saved server session). The image URL
  follows the room address (`wss://host/room` → `https://host/assets`);
  plain HTTP only for local addresses, as for `ws://`. Server refusals come
  back as the server's `AppError`. Timeouts: 10 s to connect, 60 s per
  upload, 30 s per download. One shared HTTP client reuses connections.
- **TLS.** `reqwest` with `rustls-no-provider` uses the ring provider the
  client already installs, so `aws-lc-rs` stays out of the build.
  Certificates are checked against the operating system's store
  (`rustls-platform-verifier`), where the WebSocket uses built-in Web PKI
  roots; both accept public certificates such as Cloudflare's and Let's
  Encrypt's.
- `ImageInfo` moved to the protocol crate, shared by the server, the client
  and TypeScript.
- **Tauri commands.** `table_send`, `table_live`, `table_refresh`,
  `table_upload` (the image as the raw request body) and `table_image`
  (raw bytes through `tauri::ipc::Response`).
- **`api.ts`.** `tableSend`, `tableLive`, `tableRefresh`, `tableUpload` and
  `tableImage`, which returns a `blob:` URL to revoke when no longer shown.

Tests: 3 more in `table_tests.rs` through the real desktop client (table
messages and their answers as room messages, a drag reaching the GM, a
refused change; upload, download and refusals; changes failing at once
while disconnected and working again after reconnecting), stable over
repeated runs; 2 unit tests for image URLs in the client. Workspace: 991
passed, the only failures the 10 known encounter-catalog ones. Frontend:
type check and 205 tests pass. The Tauri commands are checked by compiling.

### Step 5: interface (done)

A **Tabletop** page in the navigation, plain on purpose. It loads only when
opened (its own 360 KB bundle with `konva` and `react-konva`), so the rest
of the app starts as before.

- **`tabletopState.ts`** (pure, tested): the page's state on top of the
  server's views. An older view never replaces a newer one; a token this
  install dropped stays where it was dropped until the server answers (a
  refusal puts it back with the reason) or a view already shows it there;
  other players' drags show for 1.5 s without news and pings for 2 s. Also
  grid snapping (odd sizes on cell centres, even sizes on intersections),
  image fitting, what each token shows and whom tokens can be given to.
- **`TabletopBoard.tsx`**: map, grid and token layers; drag the board to
  pan, scroll to zoom around the cursor; a new scene or map starts fitted.
  Tokens are round with their label below. Players drag only what the
  server would let them move; drags send live positions 20 times a second
  and the drop is saved, snapped unless snapping is off. Alt+click pings.
  A token linked to a battle combatant shows an HP bar only to whoever may
  see that HP (`canViewBattleHp`: its owner).
- **`TabletopPanel.tsx`**: for the GM, scenes (create, choose, show to
  players or stop, delete with a confirmation), scene name and grid (cell
  size, offset, shown) applied with **Apply scene settings** rather than on
  every keystroke, the map (upload with preparation, **Upload original**,
  remove), adding tokens (a campaign character, a species from the catalog
  or an uploaded image; label, size, who moves it, hidden) and editing or
  removing the selected token. Players get a hint and the snapping switch.
- **`tabletopImages.ts`**: server images downloaded once per visit as
  `blob:` URLs and freed when the page closes; nothing goes to disk. Image
  preparation shrinks to 6144 px and converts to WebP at quality 0.88 with
  the engine's canvas encoder. An engine without a WebP encoder returns PNG;
  that is used only when the image had to shrink, and otherwise the
  original goes. The Linux app runs on WebKit, which may lack a WebP
  encoder, so a Linux GM's uploads can stay PNG or JPEG.
- **Trainer tokens** show the trainer's initials for everyone. The tabletop
  does not load trainer portraits. The panel suggests uploading an image.
- **Pages.** `App.tsx` shows the tabletop with a campaign open in the
  desktop app, and a note otherwise. The page asks for the table on opening
  and after every reconnect, shows a notice while offline and disables
  changes.

Tests: `tabletopState.test.ts` (views, pending drops, drags and pings,
scene choice, move permissions, snapping, image fitting, token pictures,
owners) and `TabletopPanel.test.tsx` (GM and player controls, showing a
scene, editing a token, disabled while offline): 15 new, 220 in all. The
canvas itself is not rendered in tests (no canvas in the test
environment); it needs the manual checks of step 6.

### Step 6: docs and checks (done)

- [Tabletop guide](tabletop.md) for GMs and players, with troubleshooting
  (the nginx `/assets/` block and its upload limit first) and the limits.
- [Tabletop acceptance](tabletop-acceptance.md): manual checks for a GM
  and two players on separate computers, covering what the automated tests
  cannot (the canvas, real networks, proxies, a Linux GM).
- A README section.
- Found while writing the checklist and fixed: a drop that could not even
  be sent (while disconnected) stayed where it was dropped. A drop now shows
  at once under a local ID, swapped for the request's ID when it is sent,
  and goes back if sending fails; tokens cannot be dragged while
  disconnected.

**Phase 1 is complete.** It awaits the manual checks in
[Tabletop acceptance](tabletop-acceptance.md). Next: fog of war.

## Phase 2: fog of war

### Decisions

| Topic             | Decision                                                                                                                                                                                                                       |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Model             | Shapes, not grid cells: rectangles (snapped to the grid when snapping is on) and polygons, each uncovering or covering. Everything starts covered; shapes apply in order and a later one wins. Fog survives a re-aligned grid. |
| Party tokens      | A token owned by a player stays visible to every player under fog. Only the GM's own and unowned tokens hide in it.                                                                                                            |
| What fog hides    | Tokens under it, on the server, like hidden tokens (by the token's centre), and drags through it. The map only on screen: players download the whole image. Pings are not hidden.                                              |
| GM's view         | Everything, with the fog drawn semi-transparent.                                                                                                                                                                               |
| Per scene         | **Use fog** turns it on; a scene starts with fog off.                                                                                                                                                                          |
| Not in this phase | A brush tool, line of sight and lighting, and hiding map pixels for real (a separate player map).                                                                                                                              |

### Steps

| Step                 | Contents                                                                                                                                               | Effort  |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------- |
| F1. Model and server | Fog types and changes, the covered check, polygon checks and limits, fog in players' views and live drags, protocol 118. Core and server tests.        | 1–1.5 d |
| F2. Interface        | Fog layer (opaque for players, see-through for the GM), the GM's fog tools and drawing rectangles and polygons on the board. Tests for the pure parts. | 1.5–2 d |
| F3. Docs and checks  | Fog in the tabletop guide and in the acceptance checklist.                                                                                             | 0.5 d   |

### Step F1: model and server (done)

- **Model.** `Scene::fog` (`Fog { enabled, shapes }`, defaulting to off and
  empty, so tables saved before fog load unchanged) holds `FogShape
{ reveal, points }` polygons in whole map pixels. It is kept apart from
  the scene settings, so **Apply scene settings** never undoes fog.
- **Changes**, all the GM's: `SetFog { enabled }` (shapes are kept),
  `AddFog { shape }`, `UndoFog` (the latest shape; `missing` when none) and
  `ClearFog { reveal }` (no shapes: all covered; or one shape uncovering the
  whole table).
- **Covered.** `covered(fog, x, y)`: after the shapes apply in order,
  starting covered; never when fog is off. Even-odd ray casting.
- **Shape checks.** 3–64 distinct corners within the table, some area, and
  no edge crossing or touching another except its neighbours, so every
  engine fills a shape the same way. At most 2,000 points per scene in all
  (`limit` beyond, suggesting undo or covering everything).
- **Players' views and drags.** A token is shown to players unless it is
  hidden, or it is under fog and does not belong to a player (unowned or
  the GM's). A drag reaches a player only if the token is shown both where
  it is saved and where it is dragged to, so the GM's tokens never show
  moving through fog. The GM sees everything.
- **Protocol 118.** The server schema is unchanged: fog is saved in the
  table's existing JSON.
- Until F2 the board does not draw fog yet, but players already stop
  receiving tokens under it.

Tests: 9 more core tests (shape order, party and GM tokens, drags through
fog, permissions, fog kept by scene settings, undo and clearing, shape
checks and the point budget, tables saved before fog) and 2 server tests
(a GM's token disappearing for players under fog and reappearing when
uncovered, drags into fog not relayed, fog after a restart; players refused
fog changes). Workspace: 993 passed, the only failures the 10 known
encounter-catalog ones. Frontend: 221 passed.

### Step F2: interface (done)

- **Pure helpers** (`tabletopState.ts`, tested): `coveredAt`, the server's
  covered check (checked against the server test's cases); `fogHides`, which
  tokens players miss because of fog; `rectFromDrag`, a rectangle from a
  drag in any direction, snapped outward to grid lines (at least one cell);
  `snapCorner`, polygon corners on grid intersections when snapping; and
  `polygonProblem`, the server's shape checks, so a shape the server would
  refuse is reported before sending.
- **Fog layer** between the grid and the tokens, on its own Konva layer so
  uncovering cuts holes in the fog and not the map. Opaque for players,
  half-transparent for the GM; it extends beyond the map's edges, which the
  server also counts as covered. A player's own and the party's tokens are
  drawn above it.
- **GM's board.** Tokens players miss because of fog are drawn faded;
  hidden tokens are faded with a dashed outline.
- **Drawing.** While a fog tool is active, the board stops panning and
  tokens stop dragging (the wheel still zooms; Alt+click still pings).
  Rectangle: press, drag, release. Polygon: click corners, then double-click
  or Enter to close; Backspace removes the last corner, Escape starts again.
  Previews are dashed, green to uncover and red to cover. Shortcuts work
  while a radio button or checkbox has focus, not while typing in a field.
- **Panel: Fog.** **Use fog**; once on, the tool (**Move the board and
  tokens** or **Draw fog** with **Uncover**/**Cover** and
  **Rectangle**/**Polygon**, with a hint), the points used of 2,000,
  **Undo last shape**, and **Cover everything…** / **Uncover everything…**
  with a confirmation. The tool returns to Move when the scene on the board
  does not use fog, and drawing is off while disconnected.
- Found while reviewing and fixed before commit: the polygon's keyboard
  closer could keep a stale scene after the GM switched scenes, and
  shortcuts were ignored while the just-chosen radio button had focus. The
  Rust test's bow tie (zero area, refused for that) became a lopsided one
  that really exercises the crossing check, as the frontend test does.

Tests: 6 more frontend tests (covered points, faded tokens, rectangles from
drags, snapped corners, refused shapes, the fog panel for the GM and not for
players): 227 in all. Workspace: 993 passed, the only failures the 10 known
encounter-catalog ones. The tabletop bundle grew to 367 KB; the main bundle
is unchanged. Drawing on the canvas needs the manual checks of F3.

### Step F3: docs and checks (done)

- [Tabletop guide](tabletop.md): a **Fog of war** section (what fog hides
  and what it does not, drawing rectangles and polygons, order, undo and
  clearing, turning fog off and on), four troubleshooting rows (too
  detailed, crossing shapes, party tokens in fog, missing tools) and the fog
  limits.
- [Tabletop acceptance](tabletop-acceptance.md): section 7 for a GM and
  two players, covering what the automated tests cannot (drawing, previews,
  keyboard shortcuts, fog on screen, drags through fog seen from the
  players' side).
- The README's Tabletop section mentions fog.
- Noticed while writing the checklist: with snapping on, a click without a
  drag takes the clicked square (a snapped rectangle is at least one cell).
  It is kept as a feature and documented; a code comment saying a click
  draws nothing was corrected.

**Phase 2 is complete.** It awaits section 7 of
[Tabletop acceptance](tabletop-acceptance.md).

## Review fixes (PR #7)

- **A drop lost with the connection stayed on screen.** A drop that had
  its request ID when the connection fell never got an answer (the client
  discards queued table messages on reconnecting), and the unchanged view
  after reconnecting did not clear it, so the token kept showing at the
  unsaved place and hid later moves. Now losing or regaining the connection
  clears every pending drop and other players' drags; the view asked for
  after reconnecting shows where tokens are.
- **A drag outlived its saved drop.** Observers kept seeing the last
  throttled, unsnapped drag position for up to 1.5 s after the drop was
  saved. Now a view with a token saved somewhere new (or gone) ends that
  token's drag; drags of tokens that did not move go on. A token dropped
  exactly where it started keeps its last drag for at most 1.5 s, as its
  saved place does not change; ending it there would need a drag-end
  message in the protocol.

Tests: two regression tests in `tabletopState.test.ts`, one per review
comment, failing before the fix and passing after. Frontend: 229 passed.

## Review follow-up: completed drags

Each token now carries `move_revision`, the table revision of its last saved
move. A drop advances it even when the token returns to its starting point,
so receiving clients immediately remove the preceding live drag. Unrelated
token drags continue through scene edits, renames and other saved changes.
The marker is server-assigned and travels only with tokens already visible
to the player. It survives saving and restarting; older saved tokens load
with zero, without resetting the tabletop or changing server schema 3.

This changes token snapshots: **protocol 119**, requiring matching client
and server. Regression coverage includes same-position drops, unrelated
drags, older saved data, and an observer over the real room connection and
after a server restart. Native canvas acceptance remains manual.

When integrated with the local trainer and GM campaign changes (protocol
122), the combined client and server use **protocol 123**.

## Shared laser pointer

**Protocol 124** adds the `laser` live operation. Update the server and
all clients together. The sender supplies a scene ID, map coordinates
and an `active` flag. The server attaches the authenticated actor ID
and applies the same scene visibility and rate limits as for pings.
Laser updates do not change the tabletop revision or enter saved data.

Each viewer draws a separate dot and short trail per actor on the
displayed scene. While the button is down, periodic updates keep a
stationary dot visible. A release sends `active: false`. If that message
is lost, viewers expire the dot after updates stop.

## Map preparation

**Protocol 125** adds the GM-only `preload_map` live operation. It carries
only the hash of an image currently used as a scene map. The server
relays it to campaign members without sending the private scene snapshot.
Selecting this action makes the map image available to players before
activation. It does not expose private tokens, fog or scene names.

Clients download and decode the image into a limited memory cache.
Preparation requests are transient. Players report loading, ready or error to the GM, and a successful table refresh replays the latest valid request after a reconnect. The server discards it when its map is no longer used or its GM changes. Scene activation hides the previous scene and disables interaction until the replacement map is ready; cached maps display immediately.

Validation: TypeScript, all 230 frontend tests, all 177 core library tests
and all 15 tabletop server integration tests pass. The three local review
reproductions also pass. No application binaries or installers were built.

## Protocol 127

The GM can inspect campaign image usage with `GET /assets/{campaign_id}/usage`
and submit selected hashes to `POST /assets/{campaign_id}/cleanup`. The server
rechecks eligibility under the same lock used for uploads and saved changes.
An in-memory undo stack protects uploaded token images after deletion.
Each scene keeps the latest 20 GM moves and deletions. The stack is excluded
from saved data and client views.

The server validates `roll_dice` requests and broadcasts `dice_result`
to all connected campaign members, including the sender. The client keeps
20 recent shared rolls while the tabletop is open.

## Later

- Shared drawing and notes. The current ruler and pen are local to the viewer.

## Protocol 128

Shared dice requests carry a request ID. The server remembers the latest 1024
requests per hosted campaign, scoped by player and ID, and broadcasts the same
result on retry. Reusing an ID with a different count is refused; the cache is
in-memory and bounded, so it does not survive host restart or eviction. Map
preload status is sent only to the GM and is accepted only for the current map.
Refreshing the GM table requests fresh status from connected players.
