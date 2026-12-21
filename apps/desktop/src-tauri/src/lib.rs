//! Tauri desktop shell, a client only: previews, the compendium and the
//! GM's encounter drafts run on the shared engine (`pokeverse_core`);
//! campaigns and their characters live on a PokeVerse server, reached
//! through `pokeverse_client`. The app hosts nothing.
use pokeverse_client as client;
use pokeverse_core::tabletop::{LiveOp, TableOp};
use pokeverse_core::{catalog, combat, creation, diagnostics, encounter, model::*, privacy, store};
use pokeverse_protocol::{
    AccountRequest, ImageInfo, JoinRequest, KnownServer, ReadRequest, RoomCommand, ServerMessage,
    WorkspaceRequest,
};
use std::{collections::BTreeMap, sync::Arc};
use tauri::{Emitter, Manager, State};

enum Session {
    Idle,
    Remote(client::Remote),
}
#[tauri::command]
fn encounter_habitats(state: State<AppState>) -> Result<Vec<serde_json::Value>> {
    state.catalog.habitats()
}
#[tauri::command]
fn encounter_pool(
    state: State<AppState>,
    habitat: String,
    query: String,
    offset: u32,
    habitat_ids: Option<Vec<String>>,
    limit: Option<u32>,
) -> Result<serde_json::Value> {
    let habitats = encounter::selected_habitats(&habitat, habitat_ids.as_deref(), &state.catalog)?;
    state
        .catalog
        .habitat_pool_multi(&habitats, &query, offset, limit.unwrap_or(150))
}
#[tauri::command]
fn generate_encounter(
    state: State<AppState>,
    campaign_id: String,
    trainer_id: String,
    habitat: String,
    rank: String,
    size: u32,
    seed: String,
    habitat_ids: Option<Vec<String>>,
) -> Result<encounter::TrainingEncounter> {
    encounter::generate_multi(
        &campaign_id,
        &trainer_id,
        &habitat,
        habitat_ids.as_deref(),
        &rank,
        size,
        &seed,
        &state.catalog,
    )
}
#[tauri::command]
fn encounter_drafts(state: State<AppState>) -> Result<Vec<encounter::TrainingEncounter>> {
    let store = client::lock(&state.store)?;
    let mut stmt = store
        .library
        .prepare("SELECT data FROM encounter_drafts ORDER BY rowid DESC")?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|r| Ok(serde_json::from_str(&r)?))
        .collect()
}
#[tauri::command]
fn save_encounter_draft(
    state: State<AppState>,
    campaign: Campaign,
    encounter: encounter::TrainingEncounter,
) -> Result<()> {
    let store = client::lock(&state.store)?;
    if &campaign.gm_id
        != client::campaign_players(&store)?
            .get(&campaign.id)
            .unwrap_or(&store.player_id)
        || campaign.id != encounter.campaign_id
    {
        return Err(AppError::new(
            "permission",
            "Only the GM may prepare this encounter",
        ));
    }
    encounter::validate(&encounter, &state.catalog)?;
    store.library.execute("INSERT INTO encounter_drafts VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",rusqlite::params![encounter.id,serde_json::to_string(&encounter)?])?;
    Ok(())
}
#[tauri::command]
fn delete_encounter_draft(state: State<AppState>, encounter_id: String) -> Result<()> {
    client::lock(&state.store)?
        .library
        .execute("DELETE FROM encounter_drafts WHERE id=?1", [encounter_id])?;
    Ok(())
}
#[tauri::command]
fn preview_capture(
    state: State<AppState>,
    campaign: Campaign,
    encounter: encounter::TrainingEncounter,
    individual_id: String,
    trainer_id: String,
    edited: Option<WorkflowRequest>,
) -> Result<encounter::CapturePreview> {
    let store = client::lock(&state.store)?;
    if &campaign.gm_id
        != client::campaign_players(&store)?
            .get(&campaign.id)
            .unwrap_or(&store.player_id)
    {
        return Err(AppError::new(
            "permission",
            "Only the GM can preview captures",
        ));
    }
    drop(store);
    let individual = encounter
        .individuals
        .iter()
        .find(|p| p.id == individual_id)
        .ok_or_else(|| AppError::new("missing", "Unknown individual"))?;
    let trainer = campaign
        .sheets
        .get(&trainer_id)
        .ok_or_else(|| AppError::new("missing", "Unknown trainer"))?;
    encounter::capture_preview(
        &encounter,
        individual,
        trainer,
        &campaign,
        &state.catalog,
        edited,
    )
}
pub struct AppState {
    store: client::SharedStore,
    catalog: Arc<catalog::Catalog>,
    session: tokio::sync::Mutex<Session>,
    _profile_lock: std::fs::File,
}
fn notify(app: tauri::AppHandle) -> client::Notify {
    Arc::new(move |event, value| {
        let _ = app.emit(event, value);
    })
}

/// This install's own player identity. After pairing, campaigns on that
/// server use the account's instead (`campaign_players`).
#[tauri::command]
fn install_player_id(state: State<AppState>) -> Result<String> {
    Ok(client::lock(&state.store)?.player_id.clone())
}
#[tauri::command]
fn preview_campaign_workflow(
    campaign: Campaign,
    request: WorkflowRequest,
    state: State<AppState>,
) -> WorkflowPreview {
    let old = campaign.sheets.get(&request.sheet.id);
    let trainer = request
        .sheet
        .trainer_id
        .as_ref()
        .and_then(|id| campaign.sheets.get(id));
    creation::preview(old, trainer, &request, &state.catalog)
}
#[tauri::command]
fn preview_battle_action(
    state: State<AppState>,
    campaign: Campaign,
    action: Action,
) -> Result<combat::ActionPreview> {
    combat::preview(&campaign, &action, &state.catalog)
}
/// Previews a distribution between campaign characters, against the open
/// campaign; the server applies it (`Action::TransferPoints`).
#[tauri::command]
fn preview_campaign_point_transfer(
    state: State<AppState>,
    campaign: Campaign,
    request: PointTransferRequest,
) -> Result<PointTransferResult> {
    let missing = || AppError::new("missing", "Character not in this campaign");
    let trainer = campaign
        .sheets
        .get(&request.trainer_id)
        .ok_or_else(missing)?;
    let pokemon = campaign
        .sheets
        .get(&request.pokemon_id)
        .ok_or_else(missing)?;
    pokeverse_core::points::apply(trainer, pokemon, &request, &state.catalog)
}
/// The campaign views saved on this computer that it may still read
/// offline, with where they came from and when they were saved.
#[tauri::command]
fn saved_campaigns(state: State<AppState>) -> Result<Vec<SavedCampaign>> {
    client::visible_saved(&*client::lock(&state.store)?)
}
/// Deletes one saved campaign view from this computer.
#[tauri::command]
fn delete_saved_campaign(state: State<AppState>, campaign_id: String) -> Result<Vec<String>> {
    client::lock(&state.store)?.clear_saved(store::SavedScope::One(&campaign_id))
}
#[tauri::command]
fn get_catalog(state: State<AppState>) -> Result<serde_json::Value> {
    state.catalog.bootstrap()
}
#[tauri::command]
fn compendium_detail(
    state: State<AppState>,
    kind: String,
    id: String,
) -> Result<Option<catalog::CompendiumDetail>> {
    state.catalog.compendium_detail(&kind, &id)
}
#[tauri::command]
fn catalog_entry(
    state: State<AppState>,
    kind: String,
    id: String,
) -> Result<Option<serde_json::Value>> {
    state.catalog.lookup(&kind, "AppId", &id)
}
#[tauri::command]
fn search_catalog(
    state: State<AppState>,
    kind: String,
    query: String,
    type_filter: String,
    offset: u32,
) -> Result<serde_json::Value> {
    state.catalog.search(&kind, &query, &type_filter, offset)
}
#[tauri::command]
fn list_campaigns(state: State<AppState>) -> Result<Vec<Campaign>> {
    let store = client::lock(&state.store)?;
    // Each campaign is shown as the player this install acts as there.
    let players = client::campaign_players(&store)?;
    // Saved views whose access ended or whose sign-in was forgotten are not
    // listed.
    let visible: std::collections::BTreeSet<String> = client::visible_saved(&store)?
        .into_iter()
        .map(|v| v.campaign_id)
        .collect();
    Ok(store
        .available_campaigns()?
        .iter()
        .filter(|c| visible.contains(&c.id))
        .map(|c| privacy::for_player(c, players.get(&c.id).unwrap_or(&store.player_id)))
        .collect())
}
/// The player this install acts as in each campaign it has joined.
#[tauri::command]
fn campaign_players(state: State<AppState>) -> Result<BTreeMap<String, String>> {
    client::campaign_players(&*client::lock(&state.store)?)
}
#[tauri::command]
fn list_servers(state: State<AppState>) -> Result<Vec<KnownServer>> {
    client::known_servers(&*client::lock(&state.store)?)
}
#[tauri::command]
fn forget_server(state: State<AppState>, address: String) -> Result<Vec<String>> {
    client::forget_server(&*client::lock(&state.store)?, &address)
}
#[tauri::command]
async fn server_account(
    state: State<'_, AppState>,
    address: String,
    request: AccountRequest,
) -> Result<ServerMessage> {
    client::account(&state.store, &state.catalog, &address, request).await
}
#[tauri::command]
async fn join_room(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    request: JoinRequest,
) -> Result<Campaign> {
    let mut session = state.session.lock().await;
    if !matches!(*session, Session::Idle) {
        return Err(AppError::new("session", "Leave the current room first"));
    }
    let (remote, c) = client::join(
        state.store.clone(),
        state.catalog.clone(),
        request,
        notify(app),
    )
    .await?;
    *session = Session::Remote(remote);
    Ok(c)
}
#[tauri::command]
async fn open_server_campaign(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    address: String,
    campaign_id: String,
) -> Result<Campaign> {
    let mut session = state.session.lock().await;
    if !matches!(*session, Session::Idle) {
        return Err(AppError::new("session", "Leave the current room first"));
    }
    let (remote, c) = client::open(
        state.store.clone(),
        state.catalog.clone(),
        address,
        campaign_id,
        notify(app),
    )
    .await?;
    *session = Session::Remote(remote);
    Ok(c)
}
#[tauri::command]
async fn leave_room(state: State<'_, AppState>) -> Result<()> {
    let mut session = state.session.lock().await;
    match std::mem::replace(&mut *session, Session::Idle) {
        Session::Remote(remote) => remote.task.abort(),
        Session::Idle => {}
    }
    Ok(())
}
/// "Try now": the open campaign's client reconnects at once.
#[tauri::command]
async fn retry_room(state: State<'_, AppState>) -> Result<()> {
    if let Session::Remote(remote) = &*state.session.lock().await {
        remote.retry.now();
    }
    Ok(())
}
#[tauri::command]
async fn room_command(state: State<'_, AppState>, command: RoomCommand) -> Result<Campaign> {
    let session = state.session.lock().await;
    match &*session {
        Session::Remote(remote) => {
            let sender = remote.sender.clone();
            drop(session);
            let (reply, response) = tokio::sync::oneshot::channel();
            sender
                .send((command, reply))
                .await
                .map_err(|_| AppError::new("disconnected", "Room connection stopped"))?;
            tokio::time::timeout(std::time::Duration::from_secs(15), response)
                .await
                .map_err(|_| {
                    AppError::new(
                        "timeout",
                        "No acknowledgement; retry the same command ID after reconnect",
                    )
                })?
                .map_err(|_| AppError::new("disconnected", "Connection stopped"))?
        }
        Session::Idle => Err(AppError::new("session", "Open or join a campaign first")),
    }
}
/// The open campaign's tabletop sender, room address and campaign ID.
async fn table_session(
    state: &State<'_, AppState>,
) -> Result<(client::TableSender, String, String)> {
    match &*state.session.lock().await {
        Session::Remote(remote) => Ok((
            remote.table.clone(),
            remote.address.clone(),
            remote.campaign_id.clone(),
        )),
        Session::Idle => Err(AppError::new("session", "Open or join a campaign first")),
    }
}
/// Sends a saved tabletop change. Returns the request ID that its
/// `table_accepted` or `table_failed` room message carries; the new view
/// arrives as a `table` room message.
#[tauri::command]
async fn table_send(state: State<'_, AppState>, op: TableOp) -> Result<String> {
    table_session(&state).await?.0.change(op)
}
/// Sends a drag or a ping; dropped while disconnected.
#[tauri::command]
async fn table_live(state: State<'_, AppState>, op: LiveOp) -> Result<()> {
    table_session(&state).await?.0.live(op);
    Ok(())
}
/// Asks for this player's tabletop view, which arrives as a `table` room
/// message. The interface calls it on opening the tabletop and after
/// reconnecting.
#[tauri::command]
async fn table_refresh(state: State<'_, AppState>) -> Result<()> {
    table_session(&state).await?.0.refresh()
}
/// Uploads an image the interface prepared; the GM only. The image comes
/// as the raw request body, not as JSON.
#[tauri::command]
async fn table_upload(
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<ImageInfo> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::new("validation", "Send the image as raw bytes"));
    };
    let bytes = bytes.clone();
    let (_, address, campaign_id) = table_session(&state).await?;
    client::upload_image(&state.store, &address, &campaign_id, bytes).await
}
#[tauri::command]
async fn table_presence(state: State<'_, AppState>, campaign_id: String) -> Result<Vec<String>> {
    let (_, address, current) = table_session(&state).await?;
    if current != campaign_id {
        return Err(AppError::new("session", "The campaign has changed"));
    }
    client::table_presence(&state.store, &address, &current).await
}

#[tauri::command]
async fn table_image_usage(state: State<'_, AppState>) -> Result<pokeverse_protocol::ImageUsage> {
    let (_, address, campaign_id) = table_session(&state).await?;
    client::image_usage(&state.store, &address, &campaign_id).await
}

#[tauri::command]
async fn table_cleanup_images(
    state: State<'_, AppState>,
    campaign_id: String,
    hashes: Vec<String>,
) -> Result<pokeverse_protocol::ImageCleanup> {
    let (_, address, current) = table_session(&state).await?;
    if current != campaign_id {
        return Err(AppError::new(
            "session",
            "Reopen image storage in the current campaign",
        ));
    }
    client::cleanup_images(&state.store, &address, &current, hashes).await
}

/// One of the open campaign's tabletop images, as raw bytes for a `blob:`
/// URL. Nothing is saved on this computer.
#[tauri::command]
async fn table_image(state: State<'_, AppState>, hash: String) -> Result<tauri::ipc::Response> {
    let (_, address, campaign_id) = table_session(&state).await?;
    let bytes = client::download_image(&state.store, &address, &campaign_id, &hash).await?;
    Ok(tauri::ipc::Response::new(bytes))
}
/// Asks the open campaign's server for older history or a character's
/// history. Needs a connection: the interface says so when offline.
async fn room_read(state: &State<'_, AppState>, read: ReadRequest) -> Result<ServerMessage> {
    let session = state.session.lock().await;
    match &*session {
        Session::Remote(remote) => {
            let reader = remote.reader.clone();
            drop(session);
            reader.read(read).await
        }
        Session::Idle => Err(AppError::new("session", "Open or join a campaign first")),
    }
}
#[tauri::command]
async fn campaign_workspace(
    state: State<'_, AppState>,
    request: WorkspaceRequest,
) -> Result<ServerMessage> {
    if request.operation != "list" {
        return room_read(&state, ReadRequest::Workspace { request }).await;
    }
    let mut request = request;
    let mut all = Vec::new();
    loop {
        match room_read(
            &state,
            ReadRequest::Workspace {
                request: request.clone(),
            },
        )
        .await?
        {
            ServerMessage::WorkspaceResult {
                request_id,
                records,
                recipient_ids,
            } => {
                let more = records.len() == 32;
                if let Some(last) = records.last() {
                    request.id = last.id.clone();
                }
                all.extend(records);
                if !more {
                    return Ok(ServerMessage::WorkspaceResult {
                        request_id,
                        records: all,
                        recipient_ids,
                    });
                }
            }
            _ => return Err(AppError::new("workspace", "Unexpected workspace reply")),
        }
    }
}
#[tauri::command]
async fn trainer_portrait(
    state: State<'_, AppState>,
    trainer_id: String,
    version: u32,
) -> Result<String> {
    match room_read(
        &state,
        ReadRequest::Portrait {
            trainer_id,
            version,
        },
    )
    .await?
    {
        ServerMessage::Portrait { rgba, .. } => Ok(rgba),
        _ => Err(AppError::new("portrait", "Portrait unavailable")),
    }
}
#[tauri::command]
async fn campaign_history(
    state: State<'_, AppState>,
    before: Option<u32>,
    limit: u32,
) -> Result<ServerMessage> {
    room_read(&state, ReadRequest::History { before, limit }).await
}
#[tauri::command]
async fn character_history(
    state: State<'_, AppState>,
    sheet_id: String,
    before: Option<i64>,
    limit: u32,
) -> Result<ServerMessage> {
    room_read(
        &state,
        ReadRequest::CharacterHistory {
            sheet_id,
            before,
            limit,
        },
    )
    .await
}
#[tauri::command]
fn backup(state: State<AppState>) -> Result<String> {
    client::lock(&state.store)?.backup()
}
#[tauri::command]
fn list_backups(state: State<AppState>) -> Result<Vec<String>> {
    let path = client::lock(&state.store)?.directory.join("backups");
    if !path.exists() {
        return Ok(vec![]);
    }
    Ok(std::fs::read_dir(path)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into())
        .collect())
}
#[tauri::command]
async fn restore_backup(state: State<'_, AppState>, backup_id: String) -> Result<()> {
    let session = state.session.lock().await;
    if !matches!(*session, Session::Idle) {
        return Err(AppError::new("session", "Leave the room before restoring"));
    }
    client::lock(&state.store)?.restore_backup(&backup_id)
}
/// Why the app could not open its catalog or databases; the other
/// commands are unavailable then.
struct StartupProblem(AppError);

/// The startup problem, if the app could not open its data: the window
/// shows it instead of the workspace.
#[tauri::command]
fn startup_problem(app: tauri::AppHandle) -> Option<AppError> {
    app.try_state::<StartupProblem>().map(|p| p.0.clone())
}

pub fn run() {
    let portable = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("portable-data")))
        .filter(|p| p.is_dir());
    let mut builder = tauri::Builder::default();
    if portable.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .setup(move |app| {
            let directory = portable.clone().unwrap_or(app.path().app_data_dir()?);
            std::fs::create_dir_all(&directory)?;
            let mut options = std::fs::OpenOptions::new();
            options.create(true).truncate(false).read(true).write(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                options.share_mode(0);
            }
            let profile_lock = options.open(directory.join("profile.lock"))?;
            diagnostics::initialize(&directory);
            // A catalog or database the app cannot open (one from an
            // earlier development build, say) is shown in the window
            // instead of failing the start, which would close the app with
            // no message: release builds have no console.
            let opened =
                catalog::Catalog::open(&app.path().resource_dir()?.join("resources/catalog.db"))
                    .and_then(|catalog| Ok((catalog, store::Store::open(&directory)?)));
            match opened {
                Ok((catalog, store)) => {
                    app.manage(AppState {
                        store: Arc::new(std::sync::Mutex::new(store)),
                        catalog: Arc::new(catalog),
                        session: tokio::sync::Mutex::new(Session::Idle),
                        _profile_lock: profile_lock,
                    });
                }
                Err(problem) => {
                    diagnostics::record(&problem.code);
                    app.manage(StartupProblem(problem));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            startup_problem,
            encounter_habitats,
            encounter_pool,
            generate_encounter,
            encounter_drafts,
            save_encounter_draft,
            delete_encounter_draft,
            preview_capture,
            install_player_id,
            preview_campaign_workflow,
            preview_battle_action,
            preview_campaign_point_transfer,
            saved_campaigns,
            delete_saved_campaign,
            get_catalog,
            catalog_entry,
            compendium_detail,
            search_catalog,
            list_campaigns,
            campaign_players,
            list_servers,
            forget_server,
            server_account,
            open_server_campaign,
            join_room,
            leave_room,
            retry_room,
            room_command,
            trainer_portrait,
            campaign_workspace,
            campaign_history,
            character_history,
            table_send,
            table_live,
            table_refresh,
            table_upload,
            table_image,
            table_image_usage,
            table_presence,
            table_cleanup_images,
            backup,
            list_backups,
            restore_backup
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start PokeVerse");
}
