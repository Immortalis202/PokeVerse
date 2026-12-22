//! The shared virtual tabletop: scenes with a map image, a grid and tokens
//! (docs/VIRTUAL-TABLETOP.md).
//!
//! The table is visual only: nothing here touches battle rules. It is kept
//! apart from the campaign, with its own revision, so moving a token never
//! changes the campaign's revision or history. Saved operations
//! ([`TableOp`]) change the table; live operations ([`LiveOp`]) such as drags
//! and pings are relayed to the other players and never saved.
use crate::model::{AppError, Campaign, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

pub const MAX_SCENES: usize = 20;
pub const MAX_TOKENS: usize = 200;
/// Characters in a scene's name.
pub const MAX_NAME: usize = 60;
/// Characters in a token's label.
pub const MAX_LABEL: usize = 40;
/// A token's side, in grid cells.
pub const MAX_TOKEN_SIZE: u8 = 6;
/// Grid cell size, in map pixels.
pub const MIN_CELL: f64 = 8.0;
pub const MAX_CELL: f64 = 1024.0;
/// Longest side of a map image, in pixels.
pub const MAX_IMAGE_SIDE: u32 = 6144;
/// Coordinates (map pixels) stay within this distance of the origin, so
/// tokens can sit off the map but not at absurd positions.
pub const MAX_COORD: f64 = 100_000.0;
/// Identifiers chosen by the server, and ids referring to sheets, players
/// and species.
const MAX_ID: usize = 64;
/// Fog points in one scene, all shapes together: keeps the table view, sent
/// whole after every change, small.
pub const MAX_FOG_POINTS: usize = 2000;
/// Corners of one fog shape.
pub const MAX_SHAPE_POINTS: usize = 64;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Tabletop {
    /// One more with every saved operation. Independent of the campaign's.
    pub revision: u32,
    /// The scene players see; none until the GM shows one.
    pub active_scene: Option<String>,
    pub scenes: Vec<Scene>,
    /// Ephemeral GM undo records. Never serialized or exposed to clients.
    #[serde(skip)]
    #[ts(skip)]
    pub undo_history: BTreeMap<String, Vec<UndoEntry>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UndoEntry {
    Move { before: Token, after: Token },
    Delete { token: Token, index: usize },
}
impl Tabletop {
    pub fn undo_image_hashes(&self) -> std::collections::BTreeSet<String> {
        self.undo_history
            .values()
            .flatten()
            .filter_map(|entry| match entry {
                UndoEntry::Delete { token, .. } => match &token.settings.image {
                    TokenImage::Upload { hash } => Some(hash.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Scene {
    pub id: String,
    pub settings: SceneSettings,
    /// Drawing order: later tokens are drawn above earlier ones.
    pub tokens: Vec<Token>,
    /// Kept apart from `settings`, like token places: applying scene
    /// settings never undoes fog the GM just drew.
    #[serde(default)]
    pub fog: Fog,
}

/// Fog of war over a scene. When enabled, everything starts covered and
/// the shapes apply in order: each uncovers or covers the area inside it,
/// and a later shape wins where shapes overlap. Fog hides the map from
/// players only on screen (they download the whole image), but tokens
/// under it are removed from their views ([`view_for`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Fog {
    pub enabled: bool,
    pub shapes: Vec<FogShape>,
}

/// A simple polygon (a rectangle is four corners) in whole map pixels.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct FogShape {
    /// Uncovers the area when true, covers it again when false.
    pub reveal: bool,
    pub points: Vec<[i32; 2]>,
}

/// Everything about a scene the GM sets in one go.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct SceneSettings {
    pub name: String,
    pub map: Option<MapImage>,
    pub grid: Grid,
}

/// An uploaded image, by the SHA-256 of its bytes, with its size in pixels.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct MapImage {
    pub hash: String,
    pub width: u32,
    pub height: u32,
}

/// A square grid laid over the map, in map pixels: `offset` aligns it with
/// a grid drawn on the image.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Grid {
    pub cell: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub shown: bool,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            cell: 70.0,
            offset_x: 0.0,
            offset_y: 0.0,
            shown: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Token {
    pub id: String,
    /// The token's centre, in map pixels.
    pub x: f64,
    pub y: f64,
    /// Table revision of the last saved move, even when its coordinates did
    /// not change. Zero for new tokens and tables saved before this field.
    #[serde(default)]
    pub move_revision: u32,
    pub settings: TokenSettings,
}

/// Everything about a token except its place, which only [`TableOp::MoveToken`]
/// changes: a GM editing a label never moves a token back.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct TokenSettings {
    pub label: String,
    /// Side length in grid cells, 1–6.
    pub size: u8,
    pub image: TokenImage,
    /// The campaign character this token stands for, if any.
    pub sheet_id: Option<String>,
    /// The player who may move it besides the GM. When adding a token linked
    /// to a sheet, none means the sheet's owner.
    pub owner_id: Option<String>,
    /// Hidden tokens exist only in the GM's view.
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum TokenImage {
    /// The linked sheet's own picture: its species sprite or trainer portrait.
    Sheet,
    Species {
        species_id: String,
    },
    Upload {
        hash: String,
    },
}

/// A change to the table, saved by the server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum TableOp {
    UndoToken {
        scene_id: String,
    },
    DuplicateScene {
        scene_id: String,
        name: String,
    },
    CopyParty {
        source_id: String,
        destination_id: String,
    },
    CreateScene {
        scene: SceneSettings,
    },
    UpdateScene {
        scene_id: String,
        scene: SceneSettings,
    },
    DeleteScene {
        scene_id: String,
    },
    /// Shows a scene to the players, or none.
    ActivateScene {
        scene_id: Option<String>,
    },
    AddToken {
        scene_id: String,
        x: f64,
        y: f64,
        token: TokenSettings,
    },
    MoveToken {
        scene_id: String,
        token_id: String,
        x: f64,
        y: f64,
    },
    UpdateToken {
        scene_id: String,
        token_id: String,
        token: TokenSettings,
    },
    RemoveToken {
        scene_id: String,
        token_id: String,
    },
    /// Turns a scene's fog on (everything covered but what shapes uncover)
    /// or off; its shapes are kept either way.
    SetFog {
        scene_id: String,
        enabled: bool,
    },
    AddFog {
        scene_id: String,
        shape: FogShape,
    },
    /// Removes the latest fog shape.
    UndoFog {
        scene_id: String,
    },
    /// Removes every fog shape, leaving the scene all covered, or all
    /// uncovered when `reveal`.
    ClearFog {
        scene_id: String,
        reveal: bool,
    },
}

/// A momentary action relayed to the other players and never saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum LiveOp {
    RollDice {
        count: u8,
        request_id: String,
    },
    DiceResult {
        id: String,
        request_id: String,
        dice: Vec<u8>,
    },
    PreloadMap {
        hash: String,
    },
    PreloadStatus {
        hash: String,
        status: String,
    },
    /// A token being dragged; the drop is a [`TableOp::MoveToken`].
    Drag {
        scene_id: String,
        token_id: String,
        x: f64,
        y: f64,
    },
    Ping {
        scene_id: String,
        x: f64,
        y: f64,
    },
    Laser {
        scene_id: String,
        x: f64,
        y: f64,
        active: bool,
    },
}

/// What the table needs to know about its campaign: who the GM is and which
/// characters exist, with their owners.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub gm_id: String,
    /// Sheet id to owner id, for sheets that are not archived.
    pub sheet_owners: BTreeMap<String, String>,
}
impl Context {
    pub fn new(campaign: &Campaign) -> Self {
        Self {
            gm_id: campaign.gm_id.clone(),
            sheet_owners: campaign
                .sheets
                .values()
                .filter(|s| !s.archived)
                .map(|s| (s.id.clone(), s.owner_id.clone()))
                .collect(),
        }
    }
    /// Just the GM, without sheets: enough for [`view_for`],
    /// [`authorize_live`] and [`live_visible`], which never look at sheets.
    pub fn for_gm(gm_id: &str) -> Self {
        Self {
            gm_id: gm_id.into(),
            sheet_owners: BTreeMap::new(),
        }
    }
    fn is_gm(&self, player: &str) -> bool {
        player == self.gm_id
    }
}

fn invalid(message: &str) -> AppError {
    AppError::new("validation", message)
}
fn denied(message: &str) -> AppError {
    AppError::new("permission", message)
}
fn missing(message: &str) -> AppError {
    AppError::new("missing", message)
}

fn is_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn check_id(s: &str, what: &str) -> Result<()> {
    if s.is_empty() || s.len() > MAX_ID || s.chars().any(char::is_control) {
        return Err(invalid(&format!("Invalid {what}")));
    }
    Ok(())
}
fn check_text(s: &str, max: usize, what: &str) -> Result<()> {
    if s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(invalid(&format!(
            "{what} must be at most {max} characters, without control characters"
        )));
    }
    Ok(())
}
fn check_point(x: f64, y: f64) -> Result<()> {
    if !(x.is_finite() && y.is_finite() && x.abs() <= MAX_COORD && y.abs() <= MAX_COORD) {
        return Err(invalid("Position is outside the table"));
    }
    Ok(())
}

fn check_scene(scene: &SceneSettings) -> Result<()> {
    check_text(&scene.name, MAX_NAME, "A scene's name")?;
    if scene.name.trim().is_empty() {
        return Err(invalid("Name the scene"));
    }
    if let Some(map) = &scene.map {
        if !is_hash(&map.hash) {
            return Err(invalid("Invalid map image"));
        }
        if !(1..=MAX_IMAGE_SIDE).contains(&map.width) || !(1..=MAX_IMAGE_SIDE).contains(&map.height)
        {
            return Err(invalid(&format!(
                "A map image is at most {MAX_IMAGE_SIDE} pixels per side"
            )));
        }
    }
    let grid = &scene.grid;
    if !(MIN_CELL..=MAX_CELL).contains(&grid.cell) {
        return Err(invalid(&format!(
            "Grid cells are {MIN_CELL}–{MAX_CELL} pixels"
        )));
    }
    if !(grid.offset_x.is_finite()
        && grid.offset_y.is_finite()
        && grid.offset_x.abs() <= grid.cell
        && grid.offset_y.abs() <= grid.cell)
    {
        return Err(invalid("A grid offset is at most one cell"));
    }
    Ok(())
}

fn check_token(token: &TokenSettings, ctx: &Context) -> Result<()> {
    check_text(&token.label, MAX_LABEL, "A token's label")?;
    if !(1..=MAX_TOKEN_SIZE).contains(&token.size) {
        return Err(invalid(&format!(
            "A token is 1–{MAX_TOKEN_SIZE} cells wide"
        )));
    }
    match &token.image {
        TokenImage::Sheet if token.sheet_id.is_none() => {
            return Err(invalid("Link the token to a character to use its picture"));
        }
        TokenImage::Species { species_id } => check_id(species_id, "species")?,
        TokenImage::Upload { hash } if !is_hash(hash) => {
            return Err(invalid("Invalid token image"));
        }
        _ => {}
    }
    if let Some(sheet) = &token.sheet_id {
        if !ctx.sheet_owners.contains_key(sheet) {
            return Err(missing("The token's character is not in this campaign"));
        }
    }
    if let Some(owner) = &token.owner_id {
        check_id(owner, "token owner")?;
    }
    Ok(())
}

fn scene_mut<'a>(table: &'a mut Tabletop, id: &str) -> Result<&'a mut Scene> {
    table
        .scenes
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| missing("Scene not found"))
}
fn token_index(scene: &Scene, id: &str) -> Result<usize> {
    scene
        .tokens
        .iter()
        .position(|t| t.id == id)
        .ok_or_else(|| missing("Token not found"))
}
fn id_taken(table: &Tabletop, id: &str) -> bool {
    table
        .scenes
        .iter()
        .any(|s| s.id == id || s.tokens.iter().any(|t| t.id == id))
}

/// Whether `player` may move `token` of `scene_id`: the GM always; a player
/// only their own visible token in the scene shown to everyone.
fn may_move(table: &Tabletop, ctx: &Context, player: &str, scene_id: &str, token: &Token) -> bool {
    ctx.is_gm(player)
        || (table.active_scene.as_deref() == Some(scene_id)
            && !token.settings.hidden
            && token.settings.owner_id.as_deref() == Some(player))
}

/// Applies a saved operation by `actor`. `new_id`, chosen by the server, names
/// the scene or token the operation creates and is unused otherwise.
/// Returns the next table, its revision one higher.
pub fn apply(
    table: &Tabletop,
    ctx: &Context,
    actor: &str,
    op: &TableOp,
    new_id: &str,
) -> Result<Tabletop> {
    let gm = ctx.is_gm(actor);
    if !gm && !matches!(op, TableOp::MoveToken { .. }) {
        return Err(denied("Only the GM can change the table"));
    }
    let revision = table
        .revision
        .checked_add(1)
        .ok_or_else(|| AppError::new("limit", "Table revision exhausted"))?;
    let mut next = table.clone();
    match op {
        TableOp::UndoToken { scene_id } => {
            let entry = next
                .undo_history
                .get(scene_id)
                .and_then(|entries| entries.last())
                .cloned()
                .ok_or_else(|| invalid("Nothing to undo in this scene"))?;
            let original;
            let restored;
            match entry {
                UndoEntry::Move { before, after } => {
                    let scene = scene_mut(&mut next, scene_id)?;
                    let i = token_index(scene, &after.id)?;
                    if scene.tokens[i] != after {
                        return Err(invalid(
                            "The token changed since this action; undo was not applied",
                        ));
                    }
                    scene.tokens[i].x = before.x;
                    scene.tokens[i].y = before.y;
                    scene.tokens[i].move_revision = revision;
                    original = before;
                    restored = scene.tokens[i].clone();
                }
                UndoEntry::Delete { token, index } => {
                    check_new_id(&next, &token.id)?;
                    check_token(&token.settings, ctx)?;
                    let scene = scene_mut(&mut next, scene_id)?;
                    if scene.tokens.len() >= MAX_TOKENS {
                        return Err(AppError::new("limit", "Too many tokens in this scene"));
                    }
                    original = token.clone();
                    let mut replacement = token;
                    replacement.move_revision = revision;
                    scene
                        .tokens
                        .insert(index.min(scene.tokens.len()), replacement.clone());
                    restored = replacement;
                }
            }
            let history = next.undo_history.get_mut(scene_id).unwrap();
            history.pop();
            if let Some(entry) = history.iter_mut().rev().find(|entry| match entry {
                UndoEntry::Move { after, .. } => after.id == original.id,
                UndoEntry::Delete { token, .. } => token.id == original.id,
            }) {
                if let UndoEntry::Move { after, .. } = entry {
                    if *after == original {
                        *after = restored;
                    }
                }
            }
        }
        TableOp::DuplicateScene { scene_id, name } => {
            if next.scenes.len() >= MAX_SCENES {
                return Err(AppError::new("limit", "Too many scenes"));
            }
            check_new_id(&next, new_id)?;
            let mut scene = next
                .scenes
                .iter()
                .find(|s| &s.id == scene_id)
                .ok_or_else(|| missing("Scene not found"))?
                .clone();
            scene.id = new_id.into();
            scene.settings.name = name.clone();
            check_scene(&scene.settings)?;
            for (index, token) in scene.tokens.iter_mut().enumerate() {
                let id = format!("{new_id}-{index}");
                check_new_id(&next, &id)?;
                token.id = id;
                token.move_revision = 0;
            }
            next.scenes.push(scene);
        }
        TableOp::CopyParty {
            source_id,
            destination_id,
        } => {
            if source_id == destination_id {
                return Err(invalid("Choose a different destination"));
            }
            check_new_id(&next, new_id)?;
            let source = next
                .scenes
                .iter()
                .find(|s| &s.id == source_id)
                .ok_or_else(|| missing("Scene not found"))?;
            let destination = next
                .scenes
                .iter()
                .find(|s| &s.id == destination_id)
                .ok_or_else(|| missing("Scene not found"))?;
            let mut sheets: std::collections::BTreeSet<String> = destination
                .tokens
                .iter()
                .filter_map(|t| t.settings.sheet_id.clone())
                .collect();
            let mut copies = Vec::new();
            for token in &source.tokens {
                let Some(sheet) = &token.settings.sheet_id else {
                    continue;
                };
                let Some(owner) = ctx.sheet_owners.get(sheet) else {
                    continue;
                };
                if owner == &ctx.gm_id || token.settings.hidden || !sheets.insert(sheet.clone()) {
                    continue;
                }
                let mut copy = token.clone();
                copy.id = format!("{new_id}-{}", copies.len());
                check_new_id(&next, &copy.id)?;
                copy.move_revision = 0;
                copies.push(copy);
            }
            if copies.is_empty() {
                return Err(invalid(
                    "No eligible party tokens to copy; they may already be present",
                ));
            }
            if destination.tokens.len() + copies.len() > MAX_TOKENS {
                return Err(AppError::new("limit", "Too many tokens in destination"));
            }
            let (width, height) = destination
                .settings
                .map
                .as_ref()
                .map(|m| (m.width as f64, m.height as f64))
                .unwrap_or((2000.0, 1500.0));
            let mut min_dx = f64::NEG_INFINITY;
            let mut max_dx = f64::INFINITY;
            let mut min_dy = f64::NEG_INFINITY;
            let mut max_dy = f64::INFINITY;
            for token in &copies {
                let r = token.settings.size as f64 * destination.settings.grid.cell / 2.0;
                min_dx = min_dx.max(r - token.x);
                max_dx = max_dx.min(width - r - token.x);
                min_dy = min_dy.max(r - token.y);
                max_dy = max_dy.min(height - r - token.y);
            }
            if min_dx > max_dx || min_dy > max_dy {
                return Err(invalid(
                    "Party formation does not fit on the destination map",
                ));
            }
            let dx = 0.0_f64.clamp(min_dx, max_dx);
            let dy = 0.0_f64.clamp(min_dy, max_dy);
            for token in &mut copies {
                token.x += dx;
                token.y += dy;
            }
            scene_mut(&mut next, destination_id)?.tokens.extend(copies);
        }
        TableOp::CreateScene { scene } => {
            check_scene(scene)?;
            if next.scenes.len() >= MAX_SCENES {
                return Err(AppError::new(
                    "limit",
                    format!("A campaign has at most {MAX_SCENES} scenes"),
                ));
            }
            check_new_id(&next, new_id)?;
            next.scenes.push(Scene {
                id: new_id.into(),
                settings: scene.clone(),
                tokens: vec![],
                fog: Fog::default(),
            });
        }
        TableOp::UpdateScene { scene_id, scene } => {
            check_scene(scene)?;
            scene_mut(&mut next, scene_id)?.settings = scene.clone();
        }
        TableOp::DeleteScene { scene_id } => {
            let index = next
                .scenes
                .iter()
                .position(|s| &s.id == scene_id)
                .ok_or_else(|| missing("Scene not found"))?;
            next.scenes.remove(index);
            if next.active_scene.as_ref() == Some(scene_id) {
                next.active_scene = None;
            }
        }
        TableOp::ActivateScene { scene_id } => {
            if let Some(id) = scene_id {
                scene_mut(&mut next, id)?;
            }
            next.active_scene = scene_id.clone();
        }
        TableOp::AddToken {
            scene_id,
            x,
            y,
            token,
        } => {
            check_point(*x, *y)?;
            check_token(token, ctx)?;
            check_new_id(&next, new_id)?;
            let mut settings = token.clone();
            if settings.owner_id.is_none() {
                settings.owner_id = settings
                    .sheet_id
                    .as_ref()
                    .and_then(|sheet| ctx.sheet_owners.get(sheet))
                    .cloned();
            }
            let scene = scene_mut(&mut next, scene_id)?;
            if scene.tokens.len() >= MAX_TOKENS {
                return Err(AppError::new(
                    "limit",
                    format!("A scene has at most {MAX_TOKENS} tokens"),
                ));
            }
            scene.tokens.push(Token {
                id: new_id.into(),
                x: *x,
                y: *y,
                move_revision: 0,
                settings,
            });
        }
        TableOp::MoveToken {
            scene_id,
            token_id,
            x,
            y,
        } => {
            check_point(*x, *y)?;
            let allowed = {
                let scene = next
                    .scenes
                    .iter()
                    .find(|s| &s.id == scene_id)
                    .ok_or_else(|| missing("Scene not found"))?;
                let token = &scene.tokens[token_index(scene, token_id)?];
                may_move(&next, ctx, actor, scene_id, token)
            };
            if !allowed {
                return Err(denied("You can move only your own tokens"));
            }
            let scene = scene_mut(&mut next, scene_id)?;
            let index = token_index(scene, token_id)?;
            scene.tokens[index].x = *x;
            scene.tokens[index].y = *y;
            scene.tokens[index].move_revision = revision;
        }
        TableOp::UpdateToken {
            scene_id,
            token_id,
            token,
        } => {
            check_token(token, ctx)?;
            let scene = scene_mut(&mut next, scene_id)?;
            let index = token_index(scene, token_id)?;
            scene.tokens[index].settings = token.clone();
        }
        TableOp::RemoveToken { scene_id, token_id } => {
            let scene = scene_mut(&mut next, scene_id)?;
            let index = token_index(scene, token_id)?;
            scene.tokens.remove(index);
        }
        TableOp::SetFog { scene_id, enabled } => {
            scene_mut(&mut next, scene_id)?.fog.enabled = *enabled;
        }
        TableOp::AddFog { scene_id, shape } => {
            check_shape(shape)?;
            let fog = &mut scene_mut(&mut next, scene_id)?.fog;
            let used: usize = fog.shapes.iter().map(|s| s.points.len()).sum();
            if used + shape.points.len() > MAX_FOG_POINTS {
                return Err(AppError::new(
                    "limit",
                    "This scene's fog is too detailed; undo shapes or cover everything to start again",
                ));
            }
            fog.shapes.push(shape.clone());
        }
        TableOp::UndoFog { scene_id } => {
            if scene_mut(&mut next, scene_id)?.fog.shapes.pop().is_none() {
                return Err(missing("There is no fog shape to undo"));
            }
        }
        TableOp::ClearFog { scene_id, reveal } => {
            let fog = &mut scene_mut(&mut next, scene_id)?.fog;
            fog.shapes.clear();
            if *reveal {
                let far = MAX_COORD as i32;
                fog.shapes.push(FogShape {
                    reveal: true,
                    points: vec![[-far, -far], [far, -far], [far, far], [-far, far]],
                });
            }
        }
    }
    let invalidate = match op {
        TableOp::MoveToken {
            scene_id, token_id, ..
        } if !gm => Some((scene_id, token_id)),
        TableOp::UpdateToken {
            scene_id, token_id, ..
        } => Some((scene_id, token_id)),
        _ => None,
    };
    if let Some((scene_id, token_id)) = invalidate {
        if let Some(history) = next.undo_history.get_mut(scene_id) {
            history.retain(|entry| match entry {
                UndoEntry::Move { before, .. } => &before.id != token_id,
                UndoEntry::Delete { token, .. } => &token.id != token_id,
            });
        }
    }
    if gm {
        let record = match op {
            TableOp::MoveToken {
                scene_id, token_id, ..
            } => {
                let before = table
                    .scenes
                    .iter()
                    .find(|s| &s.id == scene_id)
                    .and_then(|s| s.tokens.iter().find(|t| &t.id == token_id));
                let after = next
                    .scenes
                    .iter()
                    .find(|s| &s.id == scene_id)
                    .and_then(|s| s.tokens.iter().find(|t| &t.id == token_id));
                before.zip(after).map(|(before, after)| {
                    (
                        scene_id.clone(),
                        UndoEntry::Move {
                            before: before.clone(),
                            after: after.clone(),
                        },
                    )
                })
            }
            TableOp::RemoveToken { scene_id, token_id } => table
                .scenes
                .iter()
                .find(|s| &s.id == scene_id)
                .and_then(|s| {
                    s.tokens
                        .iter()
                        .position(|t| &t.id == token_id)
                        .map(|index| {
                            (
                                scene_id.clone(),
                                UndoEntry::Delete {
                                    token: s.tokens[index].clone(),
                                    index,
                                },
                            )
                        })
                }),
            _ => None,
        };
        if let Some((scene_id, record)) = record {
            let history = next.undo_history.entry(scene_id).or_default();
            history.push(record);
            if history.len() > 20 {
                history.remove(0);
            }
        }
    }
    if let TableOp::DeleteScene { scene_id } = op {
        next.undo_history.remove(scene_id);
    }
    next.revision = revision;
    Ok(next)
}
fn check_new_id(table: &Tabletop, id: &str) -> Result<()> {
    check_id(id, "identifier")?;
    if id_taken(table, id) {
        return Err(invalid("Identifier already used on this table"));
    }
    Ok(())
}

/// Checks that `actor` may send a live operation: a drag follows the rules of
/// a move; players ping only the scene shown to everyone.
pub fn authorize_live(table: &Tabletop, ctx: &Context, actor: &str, op: &LiveOp) -> Result<()> {
    match op {
        LiveOp::RollDice { count, request_id }
            if (1..=100).contains(count) && !request_id.is_empty() && request_id.len() <= 128 => {}
        LiveOp::RollDice { .. } => return Err(denied("Roll between 1 and 100 dice")),
        LiveOp::DiceResult { .. } => {
            return Err(denied("Only the server may produce dice results"))
        }
        LiveOp::PreloadMap { hash } => {
            if !ctx.is_gm(actor) {
                return Err(denied("Only the GM may preload a map"));
            }
            if !table.scenes.iter().any(|scene| {
                scene
                    .settings
                    .map
                    .as_ref()
                    .is_some_and(|map| &map.hash == hash)
            }) {
                return Err(missing("Map not found"));
            }
        }
        LiveOp::PreloadStatus { hash, status } => {
            if ctx.is_gm(actor)
                || hash.is_empty()
                || !matches!(status.as_str(), "loading" | "ready" | "error")
            {
                return Err(denied("Invalid preload status"));
            }
        }
        LiveOp::Drag {
            scene_id,
            token_id,
            x,
            y,
        } => {
            check_point(*x, *y)?;
            let scene = table
                .scenes
                .iter()
                .find(|s| &s.id == scene_id)
                .ok_or_else(|| missing("Scene not found"))?;
            let token = &scene.tokens[token_index(scene, token_id)?];
            if !may_move(table, ctx, actor, scene_id, token) {
                return Err(denied("You can move only your own tokens"));
            }
        }
        LiveOp::Ping { scene_id, x, y } | LiveOp::Laser { scene_id, x, y, .. } => {
            check_point(*x, *y)?;
            if !table.scenes.iter().any(|s| &s.id == scene_id) {
                return Err(missing("Scene not found"));
            }
            if !ctx.is_gm(actor) && table.active_scene.as_ref() != Some(scene_id) {
                return Err(denied("Ping the scene everyone sees"));
            }
        }
    }
    Ok(())
}

/// Whether a token at (`x`, `y`) is shown to players (never to the GM, who
/// sees everything): never when hidden; always when it belongs to a player,
/// theirs or another's (the party knows where its members are); otherwise
/// only outside fog.
fn seen_at(scene: &Scene, ctx: &Context, token: &Token, x: f64, y: f64) -> bool {
    let settings = &token.settings;
    if settings.hidden {
        return false;
    }
    let party = settings
        .owner_id
        .as_deref()
        .is_some_and(|owner| !ctx.is_gm(owner));
    party || !covered(&scene.fog, x, y)
}

/// Whether the point (`x`, `y`) is under the fog: after its shapes apply in
/// order, starting all covered. Never when the fog is off.
pub fn covered(fog: &Fog, x: f64, y: f64) -> bool {
    if !fog.enabled {
        return false;
    }
    fog.shapes.iter().fold(true, |covered, shape| {
        if inside(&shape.points, x, y) {
            !shape.reveal
        } else {
            covered
        }
    })
}
/// Even-odd ray casting. Fog shapes are simple polygons, so this agrees with
/// how the board fills them.
fn inside(points: &[[i32; 2]], x: f64, y: f64) -> bool {
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (xi, yi) = (points[i][0] as f64, points[i][1] as f64);
        let (xj, yj) = (points[j][0] as f64, points[j][1] as f64);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A fog shape must be a simple polygon of 3–64 distinct corners within the
/// table, with some area: then every engine fills it the same way.
fn check_shape(shape: &FogShape) -> Result<()> {
    let points = &shape.points;
    if !(3..=MAX_SHAPE_POINTS).contains(&points.len()) {
        return Err(invalid(&format!(
            "A fog shape has 3–{MAX_SHAPE_POINTS} corners"
        )));
    }
    let far = MAX_COORD as i32;
    if points.iter().any(|p| p[0].abs() > far || p[1].abs() > far) {
        return Err(invalid("Fog is outside the table"));
    }
    for (i, p) in points.iter().enumerate() {
        if points[i + 1..].contains(p) {
            return Err(invalid("A fog shape repeats a corner"));
        }
    }
    let twice_area: i64 = (0..points.len())
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            a[0] as i64 * b[1] as i64 - b[0] as i64 * a[1] as i64
        })
        .sum();
    if twice_area == 0 {
        return Err(invalid("A fog shape needs some area"));
    }
    let n = points.len();
    for i in 0..n {
        for j in i + 1..n {
            // Neighbouring edges share a corner; every other pair must not touch.
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (c, d) = (points[j], points[(j + 1) % n]);
            if segments_touch(a, b, c, d) {
                return Err(invalid("A fog shape must not cross itself"));
            }
        }
    }
    Ok(())
}
fn segments_touch(a: [i32; 2], b: [i32; 2], c: [i32; 2], d: [i32; 2]) -> bool {
    fn orient(p: [i32; 2], q: [i32; 2], r: [i32; 2]) -> i64 {
        let cross = (q[0] as i64 - p[0] as i64) * (r[1] as i64 - p[1] as i64)
            - (q[1] as i64 - p[1] as i64) * (r[0] as i64 - p[0] as i64);
        cross.signum()
    }
    fn on_segment(p: [i32; 2], q: [i32; 2], r: [i32; 2]) -> bool {
        r[0] >= p[0].min(q[0])
            && r[0] <= p[0].max(q[0])
            && r[1] >= p[1].min(q[1])
            && r[1] <= p[1].max(q[1])
    }
    let (o1, o2, o3, o4) = (
        orient(a, b, c),
        orient(a, b, d),
        orient(c, d, a),
        orient(c, d, b),
    );
    (o1 != o2 && o3 != o4)
        || (o1 == 0 && on_segment(a, b, c))
        || (o2 == 0 && on_segment(a, b, d))
        || (o3 == 0 && on_segment(c, d, a))
        || (o4 == 0 && on_segment(c, d, b))
}

/// Whether `viewer` should receive a live operation: the GM receives all;
/// players only those in the shown scene, no drags of tokens they cannot
/// see, and no drags through fog of tokens that hide in it.
pub fn live_visible(table: &Tabletop, ctx: &Context, viewer: &str, op: &LiveOp) -> bool {
    if matches!(op, LiveOp::PreloadStatus { .. }) {
        return ctx.is_gm(viewer);
    }
    if matches!(
        op,
        LiveOp::PreloadMap { .. } | LiveOp::RollDice { .. } | LiveOp::DiceResult { .. }
    ) {
        return true;
    }
    if ctx.is_gm(viewer) {
        return true;
    }
    let scene_id = match op {
        LiveOp::Drag { scene_id, .. }
        | LiveOp::Ping { scene_id, .. }
        | LiveOp::Laser { scene_id, .. } => scene_id,
        LiveOp::PreloadMap { .. }
        | LiveOp::PreloadStatus { .. }
        | LiveOp::RollDice { .. }
        | LiveOp::DiceResult { .. } => {
            unreachable!()
        }
    };
    if table.active_scene.as_ref() != Some(scene_id) {
        return false;
    }
    match op {
        LiveOp::Drag {
            scene_id,
            token_id,
            x,
            y,
        } => table
            .scenes
            .iter()
            .find(|s| &s.id == scene_id)
            .and_then(|s| Some((s, s.tokens.iter().find(|t| &t.id == token_id)?)))
            .is_some_and(|(s, t)| {
                // Seen where it is saved (so the player has it) and where it goes.
                seen_at(s, ctx, t, t.x, t.y) && seen_at(s, ctx, t, *x, *y)
            }),
        LiveOp::Ping { .. } | LiveOp::Laser { .. } => true,
        LiveOp::PreloadMap { .. }
        | LiveOp::PreloadStatus { .. }
        | LiveOp::RollDice { .. }
        | LiveOp::DiceResult { .. } => true,
    }
}

/// The table as `player` sees it: everything for the GM; for players only
/// the shown scene, without hidden tokens or the GM's and unowned tokens
/// under fog. The table itself is never replaced by a view.
pub fn view_for(table: &Tabletop, ctx: &Context, player: &str) -> Tabletop {
    if ctx.is_gm(player) {
        return table.clone();
    }
    Tabletop {
        revision: table.revision,
        active_scene: table.active_scene.clone(),
        scenes: table
            .scenes
            .iter()
            .filter(|s| table.active_scene.as_ref() == Some(&s.id))
            .map(|s| Scene {
                id: s.id.clone(),
                settings: s.settings.clone(),
                tokens: s
                    .tokens
                    .iter()
                    .filter(|t| seen_at(s, ctx, t, t.x, t.y))
                    .cloned()
                    .collect(),
                fog: s.fog.clone(),
            })
            .collect(),
        undo_history: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn ctx() -> Context {
        Context {
            gm_id: "gm".into(),
            sheet_owners: [("ash-sheet".into(), "ash".into())].into(),
        }
    }
    fn scene(name: &str) -> SceneSettings {
        SceneSettings {
            name: name.into(),
            map: Some(MapImage {
                hash: HASH.into(),
                width: 2000,
                height: 1500,
            }),
            grid: Grid::default(),
        }
    }
    fn token(label: &str) -> TokenSettings {
        TokenSettings {
            label: label.into(),
            size: 1,
            image: TokenImage::Species {
                species_id: "pikachu".into(),
            },
            sheet_id: None,
            owner_id: None,
            hidden: false,
        }
    }
    fn gm(table: &Tabletop, op: TableOp, id: &str) -> Tabletop {
        apply(table, &ctx(), "gm", &op, id).unwrap()
    }
    /// Scene "s1", shown, with Ash's token "ash-t" and a GM token "foe".
    fn table() -> Tabletop {
        let t = gm(
            &Tabletop::default(),
            TableOp::CreateScene {
                scene: scene("Route 1"),
            },
            "s1",
        );
        let t = gm(
            &t,
            TableOp::ActivateScene {
                scene_id: Some("s1".into()),
            },
            "",
        );
        let t = gm(
            &t,
            TableOp::AddToken {
                scene_id: "s1".into(),
                x: 100.0,
                y: 100.0,
                token: TokenSettings {
                    image: TokenImage::Sheet,
                    sheet_id: Some("ash-sheet".into()),
                    ..token("Ash")
                },
            },
            "ash-t",
        );
        gm(
            &t,
            TableOp::AddToken {
                scene_id: "s1".into(),
                x: 300.0,
                y: 300.0,
                token: token("Foe"),
            },
            "foe",
        )
    }
    fn move_op(token_id: &str) -> TableOp {
        TableOp::MoveToken {
            scene_id: "s1".into(),
            token_id: token_id.into(),
            x: 140.0,
            y: 70.0,
        }
    }
    fn code(r: Result<Tabletop>) -> String {
        r.unwrap_err().code
    }

    #[test]
    fn duplicate_scene_and_copy_party_are_private_atomic_and_deduplicated() {
        let t = table();
        let duplicate = TableOp::DuplicateScene {
            scene_id: "s1".into(),
            name: "Copy".into(),
        };
        assert_eq!(
            code(apply(&t, &ctx(), "ash", &duplicate, "new")),
            "permission"
        );
        let d = gm(&t, duplicate, "new");
        assert_eq!(d.active_scene.as_deref(), Some("s1"));
        assert_eq!(d.scenes[1].settings.name, "Copy");
        assert_eq!(d.scenes[1].fog, t.scenes[0].fog);
        assert_eq!(d.scenes[1].settings.map, t.scenes[0].settings.map);
        assert_ne!(d.scenes[1].tokens[0].id, t.scenes[0].tokens[0].id);
        assert_eq!(view_for(&d, &ctx(), "ash").scenes.len(), 1);
        let t = gm(
            &t,
            TableOp::CreateScene {
                scene: scene("Destination"),
            },
            "s2",
        );
        let op = TableOp::CopyParty {
            source_id: "s1".into(),
            destination_id: "s2".into(),
        };
        assert_eq!(code(apply(&t, &ctx(), "ash", &op, "copy")), "permission");
        let copied = gm(&t, op.clone(), "copy");
        assert_eq!(copied.scenes[0].tokens.len(), 2);
        assert_eq!(copied.scenes[1].tokens.len(), 1);
        assert_eq!(
            copied.scenes[1].tokens[0].settings.sheet_id.as_deref(),
            Some("ash-sheet")
        );
        assert_eq!(
            code(apply(&copied, &ctx(), "gm", &op, "again")),
            "validation"
        );
    }

    #[test]
    fn copy_party_checks_visibility_capacity_and_map_fit() {
        let mut t = table();
        t = gm(
            &t,
            TableOp::CreateScene {
                scene: scene("Destination"),
            },
            "s2",
        );
        let op = TableOp::CopyParty {
            source_id: "s1".into(),
            destination_id: "s2".into(),
        };
        t.scenes[0].tokens[0].settings.hidden = true;
        assert_eq!(code(apply(&t, &ctx(), "gm", &op, "copy")), "validation");
        t.scenes[0].tokens[0].settings.hidden = false;
        t.scenes[1].settings.map.as_mut().unwrap().width = 10;
        assert_eq!(code(apply(&t, &ctx(), "gm", &op, "copy")), "validation");
        t.scenes[1].settings.map.as_mut().unwrap().width = 2000;
        t.scenes[1].tokens = (0..MAX_TOKENS)
            .map(|i| Token {
                id: format!("filler-{i}"),
                x: 0.0,
                y: 0.0,
                move_revision: 0,
                settings: token("Foe"),
            })
            .collect();
        assert_eq!(code(apply(&t, &ctx(), "gm", &op, "copy")), "limit");
    }

    #[test]
    fn copying_party_translates_the_formation_without_collapsing_tokens() {
        let mut t = table();
        let mut context = ctx();
        context
            .sheet_owners
            .insert("other-sheet".into(), "misty".into());
        let mut other = t.scenes[0].tokens[0].clone();
        other.id = "other".into();
        other.settings.sheet_id = Some("other-sheet".into());
        other.x = 900.0;
        t.scenes[0].tokens[0].x = 800.0;
        t.scenes[0].tokens.push(other);
        t = gm(
            &t,
            TableOp::CreateScene {
                scene: scene("Small"),
            },
            "s2",
        );
        t.scenes[1].settings.map.as_mut().unwrap().width = 300;
        let result = apply(
            &t,
            &context,
            "gm",
            &TableOp::CopyParty {
                source_id: "s1".into(),
                destination_id: "s2".into(),
            },
            "copy",
        )
        .unwrap();
        let tokens = &result.scenes[1].tokens;
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[1].x - tokens[0].x, 100.0);
        assert!(tokens[1].x <= 265.0);
    }

    #[test]
    fn every_saved_operation_raises_the_revision_by_one() {
        let t = table();
        assert_eq!(t.revision, 4);
        let moved = apply(&t, &ctx(), "ash", &move_op("ash-t"), "").unwrap();
        assert_eq!(moved.revision, 5);
    }

    #[test]
    fn gm_undo_restores_moves_deletions_and_refuses_newer_changes() {
        let t = table();
        let moved = gm(&t, move_op("ash-t"), "");
        let undo = TableOp::UndoToken {
            scene_id: "s1".into(),
        };
        assert_eq!(code(apply(&moved, &ctx(), "ash", &undo, "")), "permission");
        let restored = gm(&moved, undo.clone(), "");
        assert_eq!(
            (
                restored.scenes[0].tokens[0].x,
                restored.scenes[0].tokens[0].y
            ),
            (100.0, 100.0)
        );
        let newer = apply(
            &moved,
            &ctx(),
            "ash",
            &TableOp::MoveToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
                x: 200.0,
                y: 200.0,
            },
            "",
        )
        .unwrap();
        assert_eq!(code(apply(&newer, &ctx(), "gm", &undo, "")), "validation");
        let deleted = gm(
            &moved,
            TableOp::RemoveToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
            },
            "",
        );
        let restored = gm(&deleted, undo.clone(), "");
        assert_eq!(restored.scenes[0].tokens[0].id, "ash-t");
        let restored = gm(&restored, undo, "");
        assert_eq!(restored.scenes[0].tokens[0].x, 100.0);
        assert!(!serde_json::to_string(&restored)
            .unwrap()
            .contains("undo_history"));
    }

    #[test]
    fn undo_interleaved_tokens_keeps_earlier_moves_undoable() {
        let t = table();
        let t = gm(&t, move_op("ash-t"), "");
        let t = gm(&t, move_op("foe"), "");
        let t = gm(
            &t,
            TableOp::MoveToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
                x: 180.0,
                y: 180.0,
            },
            "",
        );
        let undo = TableOp::UndoToken {
            scene_id: "s1".into(),
        };
        let t = gm(&t, undo.clone(), "");
        let t = gm(&t, undo.clone(), "");
        let t = gm(&t, undo, "");
        assert_eq!(
            (t.scenes[0].tokens[0].x, t.scenes[0].tokens[0].y),
            (100.0, 100.0)
        );
        assert_eq!(
            (t.scenes[0].tokens[1].x, t.scenes[0].tokens[1].y),
            (300.0, 300.0)
        );
    }

    #[test]
    fn undo_history_is_per_scene_bounded_and_not_persisted() {
        let mut t = table();
        for i in 0..25 {
            t = gm(
                &t,
                TableOp::MoveToken {
                    scene_id: "s1".into(),
                    token_id: "ash-t".into(),
                    x: i as f64,
                    y: 1.0,
                },
                "",
            );
        }
        assert_eq!(t.undo_history["s1"].len(), 20);
        let encoded = serde_json::to_string(&t).unwrap();
        let loaded: Tabletop = serde_json::from_str(&encoded).unwrap();
        assert!(loaded.undo_history.is_empty());
        let undo = TableOp::UndoToken {
            scene_id: "other".into(),
        };
        assert_eq!(code(apply(&t, &ctx(), "gm", &undo, "")), "validation");
    }

    #[test]
    fn a_drop_at_the_starting_point_still_records_a_saved_move() {
        let t = table();
        let original = &t.scenes[0].tokens[0];
        let moved = apply(
            &t,
            &ctx(),
            "ash",
            &TableOp::MoveToken {
                scene_id: "s1".into(),
                token_id: original.id.clone(),
                x: original.x,
                y: original.y,
            },
            "",
        )
        .unwrap();
        let token = &moved.scenes[0].tokens[0];
        assert_eq!((token.x, token.y), (original.x, original.y));
        assert_eq!(token.move_revision, moved.revision);
        assert!(token.move_revision > original.move_revision);
        assert_eq!(moved.scenes[0].tokens[1], t.scenes[0].tokens[1]);
        // Editing settings must not announce another drop.
        let mut settings = token.settings.clone();
        settings.label = "Renamed".into();
        let renamed = gm(
            &moved,
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: token.id.clone(),
                token: settings,
            },
            "",
        );
        assert_eq!(
            renamed.scenes[0].tokens[0].move_revision,
            token.move_revision
        );
        let loaded: Tabletop =
            serde_json::from_str(&serde_json::to_string(&renamed).unwrap()).unwrap();
        assert_eq!(loaded, renamed);
    }

    #[test]
    fn tables_saved_without_move_revisions_remain_readable() {
        let t = table();
        let mut json = serde_json::to_value(&t).unwrap();
        for scene in json["scenes"].as_array_mut().unwrap() {
            for token in scene["tokens"].as_array_mut().unwrap() {
                token.as_object_mut().unwrap().remove("move_revision");
            }
        }
        let loaded: Tabletop = serde_json::from_value(json).unwrap();
        assert_eq!(loaded, t);
    }

    #[test]
    fn a_token_linked_to_a_sheet_belongs_to_its_owner() {
        let t = table();
        let ash = &t.scenes[0].tokens[0];
        assert_eq!(ash.settings.owner_id.as_deref(), Some("ash"));
        assert_eq!(t.scenes[0].tokens[1].settings.owner_id, None);
    }

    #[test]
    fn players_move_only_their_own_visible_tokens_in_the_shown_scene() {
        let t = table();
        let moved = apply(&t, &ctx(), "ash", &move_op("ash-t"), "").unwrap();
        assert_eq!(
            (moved.scenes[0].tokens[0].x, moved.scenes[0].tokens[0].y),
            (140.0, 70.0)
        );
        assert_eq!(
            code(apply(&t, &ctx(), "ash", &move_op("foe"), "")),
            "permission"
        );
        assert_eq!(
            code(apply(&t, &ctx(), "misty", &move_op("ash-t"), "")),
            "permission"
        );

        let mut hidden = token("Ash");
        hidden.sheet_id = Some("ash-sheet".into());
        hidden.owner_id = Some("ash".into());
        hidden.hidden = true;
        let h = gm(
            &t,
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
                token: hidden,
            },
            "",
        );
        assert_eq!(
            code(apply(&h, &ctx(), "ash", &move_op("ash-t"), "")),
            "permission"
        );

        let off = gm(&t, TableOp::ActivateScene { scene_id: None }, "");
        assert_eq!(
            code(apply(&off, &ctx(), "ash", &move_op("ash-t"), "")),
            "permission"
        );
        // The GM moves anything, shown or not.
        assert!(apply(&off, &ctx(), "gm", &move_op("foe"), "").is_ok());
    }

    #[test]
    fn only_the_gm_changes_anything_but_positions() {
        let t = table();
        let ops = [
            TableOp::CreateScene {
                scene: scene("Cave"),
            },
            TableOp::ActivateScene { scene_id: None },
            TableOp::AddToken {
                scene_id: "s1".into(),
                x: 0.0,
                y: 0.0,
                token: token("Mine"),
            },
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
                token: token("Renamed"),
            },
            TableOp::RemoveToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
            },
            TableOp::DeleteScene {
                scene_id: "s1".into(),
            },
        ];
        for op in ops {
            assert_eq!(code(apply(&t, &ctx(), "ash", &op, "new")), "permission");
        }
    }

    #[test]
    fn updating_a_token_keeps_its_place() {
        let t = table();
        let moved = apply(&t, &ctx(), "ash", &move_op("ash-t"), "").unwrap();
        // The GM's edit was prepared before the move; it must not undo it.
        let edited = gm(
            &moved,
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
                token: TokenSettings {
                    owner_id: Some("ash".into()),
                    ..token("Ash Ketchum")
                },
            },
            "",
        );
        let ash = &edited.scenes[0].tokens[0];
        assert_eq!((ash.x, ash.y), (140.0, 70.0));
        assert_eq!(ash.settings.label, "Ash Ketchum");
    }

    #[test]
    fn players_see_only_the_shown_scene_without_hidden_tokens() {
        let t = table();
        let t = gm(
            &t,
            TableOp::CreateScene {
                scene: scene("Secret lair"),
            },
            "s2",
        );
        let mut foe = token("Foe");
        foe.hidden = true;
        let t = gm(
            &t,
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: "foe".into(),
                token: foe,
            },
            "",
        );
        let view = view_for(&t, &ctx(), "ash");
        assert_eq!(view.revision, t.revision);
        assert_eq!(view.scenes.len(), 1);
        assert_eq!(view.scenes[0].id, "s1");
        let ids: Vec<_> = view.scenes[0]
            .tokens
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(ids, ["ash-t"]);
        assert_eq!(view_for(&t, &ctx(), "gm"), t);

        let off = gm(&t, TableOp::ActivateScene { scene_id: None }, "");
        assert!(view_for(&off, &ctx(), "ash").scenes.is_empty());
    }

    #[test]
    fn live_operations_follow_the_same_rules() {
        let t = table();
        let drag = |token_id: &str| LiveOp::Drag {
            scene_id: "s1".into(),
            token_id: token_id.into(),
            x: 1.0,
            y: 2.0,
        };
        assert!(authorize_live(&t, &ctx(), "ash", &drag("ash-t")).is_ok());
        assert_eq!(
            authorize_live(&t, &ctx(), "ash", &drag("foe"))
                .unwrap_err()
                .code,
            "permission"
        );
        let ping = LiveOp::Ping {
            scene_id: "s1".into(),
            x: 5.0,
            y: 5.0,
        };
        assert!(authorize_live(&t, &ctx(), "ash", &ping).is_ok());
        let off = gm(&t, TableOp::ActivateScene { scene_id: None }, "");
        assert!(authorize_live(&off, &ctx(), "ash", &ping).is_err());
        assert!(authorize_live(&off, &ctx(), "gm", &ping).is_ok());
    }

    #[test]
    fn players_never_receive_live_operations_they_cannot_see() {
        let t = table();
        let mut foe = token("Foe");
        foe.hidden = true;
        let t = gm(
            &t,
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: "foe".into(),
                token: foe,
            },
            "",
        );
        let drag = |token_id: &str| LiveOp::Drag {
            scene_id: "s1".into(),
            token_id: token_id.into(),
            x: 1.0,
            y: 2.0,
        };
        assert!(live_visible(&t, &ctx(), "misty", &drag("ash-t")));
        assert!(!live_visible(&t, &ctx(), "misty", &drag("foe")));
        assert!(live_visible(&t, &ctx(), "gm", &drag("foe")));
        let off = gm(&t, TableOp::ActivateScene { scene_id: None }, "");
        assert!(!live_visible(&off, &ctx(), "misty", &drag("ash-t")));
    }

    #[test]
    fn deleting_the_shown_scene_shows_none() {
        let t = gm(
            &table(),
            TableOp::DeleteScene {
                scene_id: "s1".into(),
            },
            "",
        );
        assert!(t.scenes.is_empty());
        assert_eq!(t.active_scene, None);
    }

    #[test]
    fn invalid_input_is_refused() {
        let t = table();
        let refuse = |op: TableOp| {
            let e = apply(&t, &ctx(), "gm", &op, "new").unwrap_err();
            assert!(
                ["validation", "missing"].contains(&e.code.as_str()),
                "{op:?}: {}",
                e.code
            );
        };
        let mut s = scene("  ");
        refuse(TableOp::CreateScene { scene: s.clone() });
        s = scene(&"x".repeat(MAX_NAME + 1));
        refuse(TableOp::CreateScene { scene: s });
        let mut s = scene("Big");
        s.map.as_mut().unwrap().width = MAX_IMAGE_SIDE + 1;
        refuse(TableOp::CreateScene { scene: s });
        let mut s = scene("Bad hash");
        s.map.as_mut().unwrap().hash = "ABC".into();
        refuse(TableOp::CreateScene { scene: s });
        let mut s = scene("Tiny grid");
        s.grid.cell = 2.0;
        refuse(TableOp::CreateScene { scene: s });
        let mut s = scene("Far offset");
        s.grid.offset_x = 500.0;
        refuse(TableOp::CreateScene { scene: s });

        let add = |x: f64, token: TokenSettings| TableOp::AddToken {
            scene_id: "s1".into(),
            x,
            y: 0.0,
            token,
        };
        refuse(add(f64::NAN, token("Nan")));
        refuse(add(MAX_COORD * 2.0, token("Far")));
        refuse(add(
            0.0,
            TokenSettings {
                size: 0,
                ..token("Zero")
            },
        ));
        refuse(add(
            0.0,
            TokenSettings {
                size: 7,
                ..token("Huge")
            },
        ));
        refuse(add(0.0, token(&"x".repeat(MAX_LABEL + 1))));
        refuse(add(
            0.0,
            TokenSettings {
                image: TokenImage::Sheet,
                ..token("No sheet")
            },
        ));
        refuse(add(
            0.0,
            TokenSettings {
                sheet_id: Some("ghost".into()),
                ..token("Ghost")
            },
        ));
        refuse(add(
            0.0,
            TokenSettings {
                image: TokenImage::Upload {
                    hash: "nope".into(),
                },
                ..token("Bad upload")
            },
        ));
        refuse(TableOp::MoveToken {
            scene_id: "s1".into(),
            token_id: "nobody".into(),
            x: 0.0,
            y: 0.0,
        });
        refuse(TableOp::ActivateScene {
            scene_id: Some("nowhere".into()),
        });
        // Ids the server reuses by mistake are refused, not duplicated.
        assert!(apply(&t, &ctx(), "gm", &add(0.0, token("Twin")), "foe").is_err());
    }

    #[test]
    fn limits_are_enforced() {
        let mut t = Tabletop::default();
        for i in 0..MAX_SCENES {
            t = gm(
                &t,
                TableOp::CreateScene { scene: scene("S") },
                &format!("s{i}"),
            );
        }
        let over = apply(
            &t,
            &ctx(),
            "gm",
            &TableOp::CreateScene { scene: scene("S") },
            "extra",
        );
        assert_eq!(code(over), "limit");

        let mut t = gm(
            &Tabletop::default(),
            TableOp::CreateScene { scene: scene("S") },
            "s",
        );
        let add = TableOp::AddToken {
            scene_id: "s".into(),
            x: 0.0,
            y: 0.0,
            token: token("T"),
        };
        for i in 0..MAX_TOKENS {
            t = gm(&t, add.clone(), &format!("t{i}"));
        }
        assert_eq!(code(apply(&t, &ctx(), "gm", &add, "extra")), "limit");
    }

    #[test]
    fn operations_travel_as_tagged_json() {
        let op: TableOp = serde_json::from_value(serde_json::json!({
            "type": "move_token", "scene_id": "s1", "token_id": "t", "x": 1.5, "y": 2
        }))
        .unwrap();
        assert_eq!(
            op,
            TableOp::MoveToken {
                scene_id: "s1".into(),
                token_id: "t".into(),
                x: 1.5,
                y: 2.0
            }
        );
        let live = serde_json::to_value(LiveOp::Ping {
            scene_id: "s1".into(),
            x: 0.0,
            y: 0.0,
        })
        .unwrap();
        assert_eq!(live["type"], "ping");
    }

    // ---- Fog of war. ----

    fn rect(reveal: bool, x0: i32, y0: i32, x1: i32, y1: i32) -> FogShape {
        FogShape {
            reveal,
            points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        }
    }
    fn fog(table: &Tabletop, op: impl Fn(String) -> TableOp) -> Tabletop {
        gm(table, op("s1".into()), "")
    }
    /// The test table with fog on and the area (0,0)–(200,200) uncovered:
    /// Ash's token at (100,100) and the foe at (300,300).
    fn fogged() -> Tabletop {
        let t = fog(&table(), |scene_id| TableOp::SetFog {
            scene_id,
            enabled: true,
        });
        fog(&t, |scene_id| TableOp::AddFog {
            scene_id,
            shape: rect(true, 0, 0, 200, 200),
        })
    }

    #[test]
    fn fog_shapes_apply_in_order_over_an_all_covered_scene() {
        let mut f = Fog {
            enabled: true,
            shapes: vec![],
        };
        assert!(covered(&f, 50.0, 50.0));
        f.shapes.push(rect(true, 0, 0, 100, 100));
        assert!(!covered(&f, 50.0, 50.0));
        assert!(covered(&f, 150.0, 50.0));
        // A later cover wins inside the earlier reveal, and only there.
        f.shapes.push(rect(false, 40, 40, 60, 60));
        assert!(covered(&f, 50.0, 50.0));
        assert!(!covered(&f, 20.0, 20.0));
        // A polygon: a triangle uncovering its own inside only.
        f.shapes.push(FogShape {
            reveal: true,
            points: vec![[200, 0], [300, 0], [200, 100]],
        });
        assert!(!covered(&f, 220.0, 20.0));
        assert!(covered(&f, 290.0, 90.0));
        f.enabled = false;
        assert!(!covered(&f, 999.0, 999.0));
    }

    #[test]
    fn players_lose_the_gms_tokens_under_fog_but_never_the_partys() {
        let t = fogged();
        // The foe (unowned) stands in fog: gone for players, kept for the GM.
        let view = view_for(&t, &ctx(), "misty");
        let ids: Vec<_> = view.scenes[0]
            .tokens
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(ids, ["ash-t"]);
        assert_eq!(view.scenes[0].fog, t.scenes[0].fog);
        assert_eq!(view_for(&t, &ctx(), "gm").scenes[0].tokens.len(), 2);

        // Ash walks into the fog: still seen by Ash and by the rest of the party.
        let deep = apply(&t, &ctx(), "ash", &move_op("ash-t"), "").unwrap();
        let deep = apply(
            &deep,
            &ctx(),
            "ash",
            &TableOp::MoveToken {
                scene_id: "s1".into(),
                token_id: "ash-t".into(),
                x: 500.0,
                y: 500.0,
            },
            "",
        )
        .unwrap();
        for player in ["ash", "misty"] {
            let ids: Vec<_> = view_for(&deep, &ctx(), player).scenes[0]
                .tokens
                .iter()
                .map(|t| t.id.clone())
                .collect();
            assert_eq!(ids, ["ash-t"], "{player}");
        }

        // A token the GM keeps for themself hides in fog like an unowned one.
        let mut gms = token("Rival");
        gms.owner_id = Some("gm".into());
        let t = gm(
            &t,
            TableOp::UpdateToken {
                scene_id: "s1".into(),
                token_id: "foe".into(),
                token: gms,
            },
            "",
        );
        assert_eq!(view_for(&t, &ctx(), "ash").scenes[0].tokens.len(), 1);

        // Uncovering the foe's spot shows it; turning fog off shows everything.
        let lit = fog(&t, |scene_id| TableOp::AddFog {
            scene_id,
            shape: rect(true, 250, 250, 350, 350),
        });
        assert_eq!(view_for(&lit, &ctx(), "ash").scenes[0].tokens.len(), 2);
        let off = fog(&t, |scene_id| TableOp::SetFog {
            scene_id,
            enabled: false,
        });
        assert_eq!(view_for(&off, &ctx(), "ash").scenes[0].tokens.len(), 2);
    }

    #[test]
    fn drags_through_fog_reach_players_only_for_party_tokens() {
        let t = fogged();
        let drag = |token_id: &str, x: f64| LiveOp::Drag {
            scene_id: "s1".into(),
            token_id: token_id.into(),
            x,
            y: 100.0,
        };
        // The foe is in fog where it stands: none of its drags show.
        assert!(!live_visible(&t, &ctx(), "misty", &drag("foe", 100.0)));
        let lit = fog(&t, |scene_id| TableOp::AddFog {
            scene_id,
            shape: rect(true, 250, 0, 350, 350),
        });
        // Uncovered now, it shows while dragged in the open, not into fog.
        assert!(live_visible(&lit, &ctx(), "misty", &drag("foe", 300.0)));
        assert!(!live_visible(&lit, &ctx(), "misty", &drag("foe", 700.0)));
        assert!(live_visible(&lit, &ctx(), "gm", &drag("foe", 700.0)));
        // Ash's token shows anywhere.
        assert!(live_visible(&t, &ctx(), "misty", &drag("ash-t", 700.0)));
    }

    #[test]
    fn fog_is_the_gms_and_survives_scene_settings() {
        let t = fogged();
        for op in [
            TableOp::SetFog {
                scene_id: "s1".into(),
                enabled: false,
            },
            TableOp::AddFog {
                scene_id: "s1".into(),
                shape: rect(true, 0, 0, 10, 10),
            },
            TableOp::UndoFog {
                scene_id: "s1".into(),
            },
            TableOp::ClearFog {
                scene_id: "s1".into(),
                reveal: true,
            },
        ] {
            assert_eq!(code(apply(&t, &ctx(), "ash", &op, "")), "permission");
        }
        let renamed = gm(
            &t,
            TableOp::UpdateScene {
                scene_id: "s1".into(),
                scene: scene("Renamed"),
            },
            "",
        );
        assert_eq!(renamed.scenes[0].fog, t.scenes[0].fog);
    }

    #[test]
    fn fog_can_be_undone_and_cleared_either_way() {
        let t = fogged();
        let undone = fog(&t, |scene_id| TableOp::UndoFog { scene_id });
        assert!(undone.scenes[0].fog.shapes.is_empty());
        assert_eq!(
            code(apply(
                &undone,
                &ctx(),
                "gm",
                &TableOp::UndoFog {
                    scene_id: "s1".into()
                },
                ""
            )),
            "missing"
        );
        let dark = fog(&t, |scene_id| TableOp::ClearFog {
            scene_id,
            reveal: false,
        });
        assert!(dark.scenes[0].fog.shapes.is_empty());
        assert!(covered(&dark.scenes[0].fog, 100.0, 100.0));
        let bright = fog(&t, |scene_id| TableOp::ClearFog {
            scene_id,
            reveal: true,
        });
        let far = MAX_COORD - 1.0;
        assert!(!covered(&bright.scenes[0].fog, -far, far));
        assert!(bright.scenes[0].fog.enabled);
    }

    #[test]
    fn fog_shapes_are_simple_polygons_within_limits() {
        let t = fogged();
        let add = |points: Vec<[i32; 2]>| {
            apply(
                &t,
                &ctx(),
                "gm",
                &TableOp::AddFog {
                    scene_id: "s1".into(),
                    shape: FogShape {
                        reveal: true,
                        points,
                    },
                },
                "",
            )
        };
        assert_eq!(code(add(vec![[0, 0], [10, 0]])), "validation");
        assert_eq!(code(add(vec![[0, 0]; 65])), "validation");
        // A lopsided bow tie has area, but its edges cross.
        let crossing = add(vec![[0, 0], [10, 10], [10, 0], [0, 20]]).unwrap_err();
        assert!(
            crossing.message.contains("cross itself"),
            "{}",
            crossing.message
        );
        assert_eq!(
            code(add(vec![[0, 0], [10, 0], [10, 0], [0, 10]])),
            "validation"
        );
        assert_eq!(code(add(vec![[0, 0], [5, 5], [10, 10]])), "validation");
        let far = MAX_COORD as i32 + 1;
        assert_eq!(code(add(vec![[0, 0], [far, 0], [0, 10]])), "validation");
        // A corner touching another edge counts as crossing.
        assert_eq!(
            code(add(vec![[0, 0], [10, 0], [10, 10], [5, 0], [0, 10]])),
            "validation"
        );
        // Concave but simple is fine.
        assert!(add(vec![[0, 0], [10, 0], [10, 10], [5, 3], [0, 10]]).is_ok());

        // All shapes together stay within the scene's budget.
        let mut t = fog(&table(), |scene_id| TableOp::SetFog {
            scene_id,
            enabled: true,
        });
        for i in 0..MAX_FOG_POINTS / 4 {
            let x = i as i32 * 3;
            t = fog(&t, |scene_id| TableOp::AddFog {
                scene_id,
                shape: rect(true, x, 0, x + 2, 2),
            });
        }
        let over = apply(
            &t,
            &ctx(),
            "gm",
            &TableOp::AddFog {
                scene_id: "s1".into(),
                shape: rect(true, 0, 10, 2, 12),
            },
            "",
        );
        assert_eq!(code(over), "limit");
    }

    #[test]
    fn tables_saved_before_fog_load_without_it() {
        let t = table();
        let mut json = serde_json::to_value(&t).unwrap();
        json["scenes"][0].as_object_mut().unwrap().remove("fog");
        let loaded: Tabletop = serde_json::from_value(json).unwrap();
        assert_eq!(loaded.scenes[0].fog, Fog::default());
    }
}
