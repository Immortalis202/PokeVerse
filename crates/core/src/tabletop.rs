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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Tabletop {
    /// One more with every saved operation. Independent of the campaign's.
    pub revision: u32,
    /// The scene players see; none until the GM shows one.
    pub active_scene: Option<String>,
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Scene {
    pub id: String,
    pub settings: SceneSettings,
    /// Drawing order: later tokens are drawn above earlier ones.
    pub tokens: Vec<Token>,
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
}

/// A momentary action relayed to the other players and never saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum LiveOp {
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
    let mut next = table.clone();
    match op {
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
    }
    next.revision = table
        .revision
        .checked_add(1)
        .ok_or_else(|| AppError::new("limit", "Table revision exhausted"))?;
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
        LiveOp::Ping { scene_id, x, y } => {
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

/// Whether `viewer` should receive a live operation: the GM receives all;
/// players only those in the shown scene, and no drags of hidden tokens.
pub fn live_visible(table: &Tabletop, ctx: &Context, viewer: &str, op: &LiveOp) -> bool {
    if ctx.is_gm(viewer) {
        return true;
    }
    let scene_id = match op {
        LiveOp::Drag { scene_id, .. } | LiveOp::Ping { scene_id, .. } => scene_id,
    };
    if table.active_scene.as_ref() != Some(scene_id) {
        return false;
    }
    match op {
        LiveOp::Drag {
            scene_id, token_id, ..
        } => table
            .scenes
            .iter()
            .find(|s| &s.id == scene_id)
            .and_then(|s| s.tokens.iter().find(|t| &t.id == token_id))
            .is_some_and(|t| !t.settings.hidden),
        LiveOp::Ping { .. } => true,
    }
}

/// The table as `player` sees it: everything for the GM; for players only
/// the shown scene, without hidden tokens. The table itself is never
/// replaced by a view.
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
                    .filter(|t| !t.settings.hidden)
                    .cloned()
                    .collect(),
            })
            .collect(),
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
    fn every_saved_operation_raises_the_revision_by_one() {
        let t = table();
        assert_eq!(t.revision, 4);
        let moved = apply(&t, &ctx(), "ash", &move_op("ash-t"), "").unwrap();
        assert_eq!(moved.revision, 5);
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
}
