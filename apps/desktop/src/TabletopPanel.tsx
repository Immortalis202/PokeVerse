// The tabletop's controls beside the board: everything for the GM (scenes,
// map, grid, tokens), a hint for players. Plain controls in the workspace's
// existing styles (docs/VIRTUAL-TABLETOP.md, step 5).
import { useEffect, useRef, useState } from "react";
import TableImageStorage from "./TableImageStorage";
import {
  ChevronDown,
  ChevronRight,
  Folder,
  FolderOpen,
  Map as MapIcon,
  MoreHorizontal,
} from "lucide-react";
import type { Campaign } from "./bindings/Campaign";
import type { ImageInfo } from "./bindings/ImageInfo";
import type { Scene } from "./bindings/Scene";
import type { SceneSettings } from "./bindings/SceneSettings";
import type { TableOp } from "./bindings/TableOp";
import type { Tabletop } from "./bindings/Tabletop";
import type { Token } from "./bindings/Token";
import type { TokenImage } from "./bindings/TokenImage";
import type { TokenSettings } from "./bindings/TokenSettings";
import type { SpeciesSummary } from "./catalog";
import { sheetValues } from "./sheets";
import { encounterSprite } from "./encounterSprite";
import {
  cleanSceneFolders,
  emptySceneFolders,
  folderNameAvailable,
  moveSceneToFolder,
  readSceneFolders,
  removeSceneFolder,
  sceneFoldersKey,
  type SceneFolder,
} from "./sceneFolders";
import {
  fogPointsUsed,
  MAX_FOG_POINTS,
  sceneArea,
  tokenOwners,
  type FogTool,
} from "./tabletopState";

export type PanelProps = {
  campaign: Campaign;
  playerId: string;
  species: readonly SpeciesSummary[];
  view: Tabletop;
  scene: Scene | null;
  chooseScene: (sceneId: string) => void;
  token: Token | null;
  selectToken: (tokenId: string | null) => void;
  send: (op: TableOp) => void;
  preloadMap?: (hash: string) => void;
  uploadImage: (file: File, original: boolean) => Promise<ImageInfo>;
  snap: boolean;
  setSnap: (snap: boolean) => void;
  tool: FogTool;
  setTool: (tool: FogTool) => void;
  disabled: boolean;
  editorFocus?: number;
  scrollToTop?: () => void;
};

export default function TabletopPanel(props: PanelProps) {
  const { campaign, playerId, scene, snap, setSnap } = props;
  const [tab, setTab] = useState<"controls" | "library">("controls");
  useEffect(() => {
    if (props.token) setTab("controls");
  }, [props.token?.id, props.editorFocus]);
  const snapToggle = (
    <label className="tabletop-check">
      <input
        type="checkbox"
        checked={snap}
        onChange={(event) => setSnap(event.target.checked)}
      />
      Snap tokens to the grid
    </label>
  );
  if (campaign.gm_id !== playerId)
    return (
      <div className="tabletop-controls">
        <h2>Table</h2>
        <p>Drag your own tokens. Alt+click the board to ping.</p>
        {snapToggle}
      </div>
    );
  return (
    <div className="tabletop-controls">
      <div className="tabletop-row tabletop-tabs" aria-label="Tabletop panel">
        <button
          aria-pressed={tab === "controls"}
          onClick={() => {
            setTab("controls");
            props.scrollToTop?.();
          }}
        >
          Controls
        </button>
        <button
          aria-pressed={tab === "library"}
          onClick={() => {
            setTab("library");
            props.scrollToTop?.();
          }}
        >
          Token library
        </button>
      </div>
      <div hidden={tab !== "library"}>
        {scene ? (
          <TokenAdder key={`add-${scene.id}`} {...props} scene={scene} />
        ) : (
          <p>Create a scene first.</p>
        )}
      </div>
      <div hidden={tab !== "controls"}>
        {scene && props.token && (
          <TokenEditor
            key={props.token.id}
            {...props}
            scene={scene}
            token={props.token}
          />
        )}
        {scene && <SceneEditor key={scene.id} {...props} scene={scene} />}
        {scene && (
          <details className="tabletop-disclosure">
            <summary>Fog controls</summary>
            <FogControls key={`fog-${scene.id}`} {...props} scene={scene} />
          </details>
        )}
        <SceneList key={JSON.stringify([campaign.id, playerId])} {...props} />
        <TableImageStorage campaignId={campaign.id} disabled={props.disabled} />
        <details className="tabletop-disclosure">
          <summary>Board controls</summary>
          <section>
            {snapToggle}
            <p className="tabletop-hint">
              Drag the board to move around, scroll to zoom, Alt+click to ping.
              Click a token to edit it.
            </p>
          </section>
        </details>
      </div>
    </div>
  );
}

function SceneList({
  view,
  scene,
  chooseScene,
  send,
  disabled,
  campaign,
  playerId,
}: PanelProps) {
  const [name, setName] = useState("");
  const treeRef = useRef<HTMLElement>(null);
  const [folderName, setFolderName] = useState("");
  const key = sceneFoldersKey(campaign.id, playerId);
  const [initial] = useState(() => {
    try {
      return {
        folders:
          typeof window === "undefined"
            ? emptySceneFolders()
            : readSceneFolders(window.localStorage, key),
        unavailable: false,
      };
    } catch {
      return { folders: emptySceneFolders(), unavailable: true };
    }
  });
  const [folders, setFolders] = useState(initial.folders);
  const [storageUnavailable, setStorageUnavailable] = useState(
    initial.unavailable,
  );
  useEffect(() => {
    const root = treeRef.current;
    if (!root) return;
    const toggle = (event: Event) => {
      const current = event.target as HTMLDetailsElement;
      if (!current.matches("details.scene-tree-actions") || !current.open)
        return;
      root
        .querySelectorAll<HTMLDetailsElement>(
          "details.scene-tree-actions[open]",
        )
        .forEach((item) => {
          if (item !== current) item.open = false;
        });
      current.classList.remove("opens-up");
      const panel = current.closest(".tabletop-panel");
      const menu = current.querySelector<HTMLElement>(".scene-tree-menu");
      if (
        panel &&
        menu &&
        menu.getBoundingClientRect().bottom >
          panel.getBoundingClientRect().bottom
      )
        current.classList.add("opens-up");
    };
    const click = (event: MouseEvent) => {
      if (
        (event.target as Element | null)?.closest("details.scene-tree-actions")
      )
        return;
      root
        .querySelectorAll<HTMLDetailsElement>(
          "details.scene-tree-actions[open]",
        )
        .forEach((item) => {
          item.open = false;
        });
    };
    const keydown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      root
        .querySelectorAll<HTMLDetailsElement>(
          "details.scene-tree-actions[open]",
        )
        .forEach((item) => {
          item.open = false;
          item.querySelector("summary")?.focus();
        });
    };
    root.addEventListener("toggle", toggle, true);
    document.addEventListener("click", click);
    document.addEventListener("keydown", keydown);
    return () => {
      root.removeEventListener("toggle", toggle, true);
      document.removeEventListener("click", click);
      document.removeEventListener("keydown", keydown);
    };
  }, []);
  useEffect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(folders));
    } catch {
      setStorageUnavailable(true);
    }
  }, [key, folders]);
  useEffect(() => {
    setFolders((current) =>
      cleanSceneFolders(current, new Set(view.scenes.map((item) => item.id))),
    );
  }, [view.scenes]);
  const scenesIn = (folderId: string | null) =>
    view.scenes.filter(
      (item) => (folders.assignments[item.id] ?? null) === folderId,
    );
  const sceneItems = (items: Scene[]) => (
    <ul className="scene-tree-children">
      {items.map((s) => (
        <li
          key={s.id}
          className="scene-tree-row"
          draggable
          onDragStart={(event) => {
            event.dataTransfer.effectAllowed = "move";
            event.dataTransfer.setData("application/x-pokeverse-scene", s.id);
          }}
        >
          <button
            className={`scene-tree-select ${s.id === scene?.id ? "selected" : ""}`}
            aria-pressed={s.id === scene?.id}
            title={s.settings.name}
            onClick={() => chooseScene(s.id)}
          >
            <MapIcon size={15} aria-hidden="true" />
            <span>{s.settings.name}</span>
            {s.id === view.active_scene && <span className="pill">Shown</span>}
          </button>
          <details className="scene-tree-actions">
            <summary
              aria-label={`Actions for ${s.settings.name}`}
              title="Scene actions"
            >
              <MoreHorizontal size={16} aria-hidden="true" />
            </summary>
            <div
              className="scene-tree-menu"
              role="group"
              aria-label={`Move ${s.settings.name}`}
            >
              <span>Move to</span>
              {[{ id: "", name: "Unfiled" }, ...folders.folders].map(
                (folder) => (
                  <button
                    key={folder.id}
                    disabled={(folders.assignments[s.id] ?? "") === folder.id}
                    onClick={(event) => {
                      setFolders((current) =>
                        moveSceneToFolder(current, s.id, folder.id),
                      );
                      event.currentTarget
                        .closest("details")
                        ?.removeAttribute("open");
                    }}
                  >
                    {folder.name}
                  </button>
                ),
              )}
            </div>
          </details>
        </li>
      ))}
    </ul>
  );
  return (
    <section ref={treeRef}>
      <h2>Scenes</h2>
      {view.scenes.length === 0 && <p>No scenes yet. Create one to start.</p>}
      <p className="tabletop-hint">Folders are local to this device.</p>
      {storageUnavailable && (
        <p role="status" className="tabletop-problem">
          Folder changes are available only for this session.
        </p>
      )}
      <details className="scene-tree-create">
        <summary>New folder</summary>
        <form
          className="tabletop-row tabletop-folder-create"
          onSubmit={(event) => {
            event.preventDefault();
            const trimmed = folderName.trim();
            if (
              !folderNameAvailable(trimmed, folders.folders) ||
              folders.folders.length >= 100
            )
              return;
            setFolders((current) => ({
              ...current,
              folders: [
                ...current.folders,
                { id: crypto.randomUUID(), name: trimmed, collapsed: false },
              ],
            }));
            setFolderName("");
          }}
        >
          <input
            aria-label="New folder name"
            placeholder="New folder name"
            maxLength={60}
            value={folderName}
            onChange={(event) => setFolderName(event.target.value)}
          />
          <button
            type="submit"
            disabled={
              !folderNameAvailable(folderName, folders.folders) ||
              folders.folders.length >= 100
            }
          >
            Create folder
          </button>
        </form>
      </details>
      {folderName.trim() &&
        !folderNameAvailable(folderName, folders.folders) && (
          <p className="tabletop-problem">
            Choose a unique folder name. Unfiled is reserved.
          </p>
        )}
      {folders.folders.map((folder) => (
        <SceneFolderSection
          key={folder.id}
          folder={folder}
          onDropScene={(event) => {
            event.preventDefault();
            const id = event.dataTransfer.getData(
              "application/x-pokeverse-scene",
            );
            if (view.scenes.some((s) => s.id === id))
              setFolders((current) =>
                moveSceneToFolder(current, id, folder.id),
              );
          }}
          count={scenesIn(folder.id).length}
          shown={scenesIn(folder.id).some(
            (item) => item.id === view.active_scene,
          )}
          nameValid={(name) =>
            folderNameAvailable(name, folders.folders, folder.id)
          }
          onChange={(next) =>
            setFolders((current) => ({
              ...current,
              folders: current.folders.map((item) =>
                item.id === next.id ? next : item,
              ),
            }))
          }
          onDelete={() =>
            setFolders((current) => removeSceneFolder(current, folder.id))
          }
        >
          {sceneItems(scenesIn(folder.id))}
        </SceneFolderSection>
      ))}
      <div
        className="scene-tree-unfiled"
        onDragOver={(event) => event.preventDefault()}
        onDrop={(event) => {
          event.preventDefault();
          const id = event.dataTransfer.getData(
            "application/x-pokeverse-scene",
          );
          if (view.scenes.some((s) => s.id === id))
            setFolders((current) => moveSceneToFolder(current, id, ""));
        }}
      >
        <div className="scene-tree-group">
          <FolderOpen size={16} aria-hidden="true" /> Unfiled
        </div>
        {sceneItems(scenesIn(null))}
      </div>
      <form
        className="tabletop-row tabletop-create-scene"
        onSubmit={(event) => {
          event.preventDefault();
          if (!name.trim()) return;
          send({
            type: "create_scene",
            scene: { name: name.trim(), map: null, grid: defaultGrid },
          });
          setName("");
        }}
      >
        <input
          aria-label="New scene name"
          placeholder="New scene name"
          maxLength={60}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <button
          type="submit"
          className="primary"
          disabled={disabled || !name.trim()}
        >
          Create
        </button>
      </form>
    </section>
  );
}

function SceneFolderSection({
  folder,
  onDropScene,
  count,
  shown,
  nameValid,
  onChange,
  onDelete,
  children,
}: {
  folder: SceneFolder;
  onDropScene: (event: React.DragEvent) => void;
  count: number;
  shown: boolean;
  nameValid: (name: string) => boolean;
  onChange: (folder: SceneFolder) => void;
  onDelete: () => void;
  children: React.ReactNode;
}) {
  const [renaming, setRenaming] = useState(false);
  const [draft, setDraft] = useState(folder.name);
  return (
    <div
      className="tabletop-folder"
      onDragOver={(event) => event.preventDefault()}
      onDrop={onDropScene}
    >
      <div className="scene-tree-folder-row">
        <button
          className="scene-tree-folder-toggle"
          aria-expanded={!folder.collapsed}
          onClick={() => onChange({ ...folder, collapsed: !folder.collapsed })}
        >
          {folder.collapsed ? (
            <ChevronRight size={15} />
          ) : (
            <ChevronDown size={15} />
          )}
          {folder.collapsed ? <Folder size={16} /> : <FolderOpen size={16} />}
          <span title={folder.name}>{folder.name}</span>
          <small>{count}</small>
          {folder.collapsed && shown && <span className="pill">Shown</span>}
        </button>
        <details className="scene-tree-actions">
          <summary
            aria-label={`Actions for folder ${folder.name}`}
            title="Folder actions"
          >
            <MoreHorizontal size={16} />
          </summary>
          <div className="scene-tree-menu">
            <button
              aria-label={`Rename folder ${folder.name}`}
              onClick={(event) => {
                setDraft(folder.name);
                setRenaming(true);
                event.currentTarget.closest("details")?.removeAttribute("open");
              }}
            >
              Rename
            </button>
            <button
              aria-label={`Delete folder ${folder.name}`}
              onClick={onDelete}
            >
              Delete folder
            </button>
          </div>
        </details>
      </div>
      {renaming && (
        <form
          className="tabletop-row"
          onSubmit={(event) => {
            event.preventDefault();
            if (!nameValid(draft)) return;
            onChange({ ...folder, name: draft.trim() });
            setRenaming(false);
          }}
        >
          <input
            aria-label={`New name for ${folder.name}`}
            value={draft}
            maxLength={60}
            onChange={(event) => setDraft(event.target.value)}
          />
          <button type="submit" disabled={!nameValid(draft)}>
            Save
          </button>
          <button type="button" onClick={() => setRenaming(false)}>
            Cancel
          </button>
        </form>
      )}
      {renaming && draft.trim() && !nameValid(draft) && (
        <p className="tabletop-problem">
          Choose a unique folder name. Unfiled is reserved.
        </p>
      )}
      {!folder.collapsed && children}
    </div>
  );
}
const defaultGrid = { cell: 70, offset_x: 0, offset_y: 0, shown: true };

function SceneEditor({
  view,
  scene,
  send,
  preloadMap,
  uploadImage,
  disabled,
}: PanelProps & { scene: Scene }) {
  const settings = scene.settings;
  const [name, setName] = useState(settings.name);
  const [cell, setCell] = useState(String(settings.grid.cell));
  const [offsetX, setOffsetX] = useState(String(settings.grid.offset_x));
  const [offsetY, setOffsetY] = useState(String(settings.grid.offset_y));
  const [shown, setShown] = useState(settings.grid.shown);
  const [original, setOriginal] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [problem, setProblem] = useState("");
  const [deleting, setDeleting] = useState(false);
  const [duplicate, setDuplicate] = useState(false);
  const [duplicateName, setDuplicateName] = useState(
    () => `${settings.name.slice(0, 53)} copy`,
  );
  const [partySource, setPartySource] = useState("");
  const [preloadRequested, setPreloadRequested] = useState<string | null>(null);
  const update = (changes: Partial<SceneSettings>) =>
    send({
      type: "update_scene",
      scene_id: scene.id,
      scene: { ...settings, ...changes },
    });
  const grid = {
    cell: Number(cell),
    offset_x: Number(offsetX),
    offset_y: Number(offsetY),
    shown,
  };
  const gridValid =
    grid.cell >= 8 &&
    grid.cell <= 1024 &&
    Math.abs(grid.offset_x) <= grid.cell &&
    Math.abs(grid.offset_y) <= grid.cell;
  const shownToPlayers = view.active_scene === scene.id;
  return (
    <section>
      <h3>{settings.name}</h3>
      <div className="tabletop-scene-actions">
        <button
          aria-label="Preload map for players"
          title="Preload map for players"
          disabled={disabled || !settings.map || !preloadMap}
          onClick={() => {
            if (settings.map && preloadMap) {
              preloadMap(settings.map.hash);
              setPreloadRequested(settings.map.hash);
            }
          }}
        >
          Preload
        </button>
        <button
          className="primary"
          aria-label={
            shownToPlayers ? "Stop showing to players" : "Show to players"
          }
          title={shownToPlayers ? "Stop showing to players" : "Show to players"}
          disabled={disabled}
          onClick={() =>
            send({
              type: "activate_scene",
              scene_id: shownToPlayers ? null : scene.id,
            })
          }
        >
          {shownToPlayers ? "Stop showing" : "Show to players"}
        </button>
      </div>
      <button
        disabled={disabled}
        title="Undo recent GM token moves or deletions in this scene. History lasts until the server restarts."
        onClick={() => send({ type: "undo_token", scene_id: scene.id })}
      >
        Undo token action
      </button>
      {preloadRequested && preloadRequested === settings.map?.hash && (
        <p role="status">
          Preload requested for connected players. Repeat after reconnecting;
          readiness is not confirmed.
        </p>
      )}
      <details className="tabletop-disclosure">
        <summary>Scene settings</summary>
        <div className="tabletop-scene-operations">
          <button
            disabled={disabled || view.scenes.length >= 20}
            onClick={() => setDuplicate(!duplicate)}
          >
            Duplicate scene
          </button>
          {duplicate && (
            <form
              onSubmit={(event) => {
                event.preventDefault();
                if (!duplicateName.trim()) return;
                send({
                  type: "duplicate_scene",
                  scene_id: scene.id,
                  name: duplicateName.trim(),
                });
                setDuplicate(false);
              }}
            >
              <label>
                Copy name
                <input
                  maxLength={60}
                  value={duplicateName}
                  onChange={(event) => setDuplicateName(event.target.value)}
                />
              </label>
              <button
                disabled={disabled || !duplicateName.trim()}
                type="submit"
              >
                Create copy
              </button>
              <button type="button" onClick={() => setDuplicate(false)}>
                Cancel
              </button>
            </form>
          )}
          <label>
            Copy party from
            <select
              value={partySource}
              onChange={(event) => setPartySource(event.target.value)}
            >
              <option value="">Choose a scene…</option>
              {view.scenes
                .filter((s) => s.id !== scene.id)
                .map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.settings.name}
                  </option>
                ))}
            </select>
          </label>
          <button
            disabled={
              disabled ||
              !partySource ||
              !view.scenes.some((s) => s.id === partySource)
            }
            onClick={() =>
              send({
                type: "copy_party",
                source_id: partySource,
                destination_id: scene.id,
              })
            }
          >
            Copy party tokens
          </button>
          <p className="tabletop-hint">
            Copies visible tokens linked to player-owned characters. Existing
            characters stay in place.
          </p>
        </div>
        <label>
          Name
          <input
            maxLength={60}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
        </label>
        <fieldset>
          <legend>Grid</legend>
          <label>
            Cell size (map pixels)
            <input
              type="number"
              min={8}
              max={1024}
              value={cell}
              onChange={(event) => setCell(event.target.value)}
            />
          </label>
          <div className="tabletop-grid-offsets">
            <label>
              Offset X
              <input
                type="number"
                value={offsetX}
                onChange={(event) => setOffsetX(event.target.value)}
              />
            </label>
            <label>
              Offset Y
              <input
                type="number"
                value={offsetY}
                onChange={(event) => setOffsetY(event.target.value)}
              />
            </label>
          </div>
          <label className="tabletop-check">
            <input
              type="checkbox"
              checked={shown}
              onChange={(event) => setShown(event.target.checked)}
            />
            Show the grid
          </label>
          {!gridValid && (
            <p className="tabletop-hint">
              Cells are 8–1024 pixels; an offset is at most one cell.
            </p>
          )}
        </fieldset>
        <button
          disabled={disabled || !gridValid || !name.trim()}
          onClick={() => update({ name: name.trim(), grid })}
        >
          Apply scene settings
        </button>
        <fieldset>
          <legend>Map</legend>
          <p className="tabletop-hint">
            {settings.map
              ? `${settings.map.width} × ${settings.map.height} pixels.`
              : "No map: a blank board."}
          </p>
          <label>
            {settings.map ? "Replace the map" : "Upload a map"}
            <input
              type="file"
              accept="image/png,image/jpeg,image/webp"
              disabled={disabled || uploading}
              onChange={async (event) => {
                const file = event.target.files?.[0];
                event.target.value = "";
                if (!file) return;
                setUploading(true);
                setProblem("");
                try {
                  const image = await uploadImage(file, original);
                  update({
                    map: {
                      hash: image.hash,
                      width: image.width,
                      height: image.height,
                    },
                  });
                } catch (e) {
                  setProblem(messageOf(e));
                } finally {
                  setUploading(false);
                }
              }}
            />
          </label>
          <label className="tabletop-check">
            <input
              type="checkbox"
              checked={original}
              onChange={(event) => setOriginal(event.target.checked)}
            />
            Upload original (no shrinking or conversion, for maps with fine
            text)
          </label>
          {uploading && <p role="status">Uploading…</p>}
          {problem && <p className="tabletop-problem">{problem}</p>}
          {settings.map && (
            <button disabled={disabled} onClick={() => update({ map: null })}>
              Remove the map
            </button>
          )}
        </fieldset>
        {deleting ? (
          <div className="tabletop-row">
            <button
              disabled={disabled}
              onClick={() => send({ type: "delete_scene", scene_id: scene.id })}
            >
              Delete “{settings.name}” and its tokens
            </button>
            <button onClick={() => setDeleting(false)}>Keep</button>
          </div>
        ) : (
          <button onClick={() => setDeleting(true)}>Delete scene…</button>
        )}
      </details>
    </section>
  );
}

function FogControls({
  scene,
  send,
  tool,
  setTool,
  disabled,
}: PanelProps & { scene: Scene }) {
  const [clearing, setClearing] = useState<"cover" | "reveal" | null>(null);
  const fog = scene.fog;
  const drawing = tool.kind !== "move";
  const reveal = tool.kind === "move" || tool.reveal;
  const shape = tool.kind === "polygon" ? "polygon" : "rect";
  const choose = (next: { reveal?: boolean; shape?: "rect" | "polygon" }) =>
    setTool({ kind: next.shape ?? shape, reveal: next.reveal ?? reveal });
  return (
    <section>
      <h3>Fog</h3>
      <label className="tabletop-check">
        <input
          type="checkbox"
          checked={fog.enabled}
          disabled={disabled}
          onChange={(event) =>
            send({
              type: "set_fog",
              scene_id: scene.id,
              enabled: event.target.checked,
            })
          }
        />
        Use fog (players see only what you uncover)
      </label>
      {fog.enabled && (
        <>
          <fieldset>
            <legend>Tool</legend>
            <label className="tabletop-check">
              <input
                type="radio"
                name="fog-tool"
                checked={!drawing}
                onChange={() => setTool({ kind: "move" })}
              />
              Move the board and tokens
            </label>
            <label className="tabletop-check">
              <input
                type="radio"
                name="fog-tool"
                checked={drawing}
                disabled={disabled}
                onChange={() => choose({})}
              />
              Draw fog
            </label>
          </fieldset>
          {drawing && (
            <fieldset>
              <legend>Drawing</legend>
              <div className="tabletop-row">
                <label className="tabletop-check">
                  <input
                    type="radio"
                    name="fog-mode"
                    checked={reveal}
                    onChange={() => choose({ reveal: true })}
                  />
                  Uncover
                </label>
                <label className="tabletop-check">
                  <input
                    type="radio"
                    name="fog-mode"
                    checked={!reveal}
                    onChange={() => choose({ reveal: false })}
                  />
                  Cover
                </label>
              </div>
              <div className="tabletop-row">
                <label className="tabletop-check">
                  <input
                    type="radio"
                    name="fog-shape"
                    checked={shape === "rect"}
                    onChange={() => choose({ shape: "rect" })}
                  />
                  Rectangle
                </label>
                <label className="tabletop-check">
                  <input
                    type="radio"
                    name="fog-shape"
                    checked={shape === "polygon"}
                    onChange={() => choose({ shape: "polygon" })}
                  />
                  Polygon
                </label>
              </div>
              <p className="tabletop-hint">
                {shape === "rect"
                  ? "Drag on the board to draw a rectangle; with snapping it follows the grid."
                  : "Click each corner, then double-click or press Enter to close the shape. Backspace removes the last corner, Escape starts again."}
              </p>
            </fieldset>
          )}
          <p className="tabletop-hint">
            {fogPointsUsed(fog)} of {MAX_FOG_POINTS} fog points used.
          </p>
          <div className="tabletop-row">
            <button
              disabled={disabled || !fog.shapes.length}
              onClick={() => send({ type: "undo_fog", scene_id: scene.id })}
            >
              Undo last shape
            </button>
          </div>
          {clearing ? (
            <div className="tabletop-row">
              <button
                disabled={disabled}
                onClick={() => {
                  send({
                    type: "clear_fog",
                    scene_id: scene.id,
                    reveal: clearing === "reveal",
                  });
                  setClearing(null);
                }}
              >
                {clearing === "reveal"
                  ? "Uncover the whole scene"
                  : "Cover the whole scene"}
              </button>
              <button onClick={() => setClearing(null)}>Keep the fog</button>
            </div>
          ) : (
            <div className="tabletop-row">
              <button disabled={disabled} onClick={() => setClearing("cover")}>
                Cover everything…
              </button>
              <button disabled={disabled} onClick={() => setClearing("reveal")}>
                Uncover everything…
              </button>
            </div>
          )}
        </>
      )}
    </section>
  );
}

type Source = "character" | "species" | "image";

function TokenAdder({
  campaign,
  species,
  scene,
  send,
  uploadImage,
  disabled,
}: PanelProps & { scene: Scene }) {
  const [source, setSource] = useState<Source>("character");
  const [sheetId, setSheetId] = useState("");
  const [query, setQuery] = useState("");
  const [libraryQuery, setLibraryQuery] = useState("");
  const [speciesId, setSpeciesId] = useState("");
  const [upload, setUpload] = useState<ImageInfo | null>(null);
  const [uploading, setUploading] = useState(false);
  const [problem, setProblem] = useState("");
  const [label, setLabel] = useState("");
  const [size, setSize] = useState(1);
  const [owner, setOwner] = useState("");
  const [hidden, setHidden] = useState(false);
  const characters = sheetValues(campaign.sheets)
    .filter((s) => !s.archived)
    .sort((a, b) => a.name.localeCompare(b.name));
  const sheet = characters.find((s) => s.id === sheetId);
  const chosenSpecies = species.find((s) => s.AppId === speciesId);
  const matches = query.trim()
    ? species
        .filter((s) =>
          s.Name.toLowerCase().includes(query.trim().toLowerCase()),
        )
        .slice(0, 8)
    : [];
  const image: TokenImage | null =
    source === "character"
      ? sheet
        ? { type: "sheet" }
        : null
      : source === "species"
        ? chosenSpecies
          ? { type: "species", species_id: chosenSpecies.AppId }
          : null
        : upload
          ? { type: "upload", hash: upload.hash }
          : null;
  const fallbackLabel =
    source === "character"
      ? sheet?.name
      : source === "species"
        ? chosenSpecies?.Name
        : "";
  const add = (
    directSpecies?: (typeof species)[number],
    directSheet?: (typeof characters)[number],
  ) => {
    const addedImage: TokenImage | null = directSheet
      ? { type: "sheet" }
      : directSpecies
        ? { type: "species", species_id: directSpecies.AppId }
        : image;
    if (!addedImage) return;
    const area = sceneArea(scene);
    const token: TokenSettings = {
      label: (
        directSheet?.name ||
        directSpecies?.Name ||
        label.trim() ||
        fallbackLabel ||
        ""
      ).slice(0, 40),
      size: directSheet ? 1 : size,
      image: addedImage,
      sheet_id:
        directSheet?.id ??
        (!directSpecies && source === "character" ? sheetId : null),
      // Empty for a character: the server gives it to the character's owner.
      owner_id: directSheet ? null : owner || null,
      hidden: directSheet ? false : hidden,
    };
    send({
      type: "add_token",
      scene_id: scene.id,
      x: area.width / 2,
      y: area.height / 2,
      token,
    });
    setLabel("");
  };
  return (
    <section>
      <h3>Add a token</h3>
      <label>
        Campaign library
        <input
          type="search"
          value={libraryQuery}
          placeholder="Search characters"
          onChange={(e) => setLibraryQuery(e.target.value)}
        />
      </label>
      <ul className="tabletop-list tabletop-library">
        {characters
          .filter((s) =>
            s.name.toLowerCase().includes(libraryQuery.trim().toLowerCase()),
          )
          .map((s) => {
            const sprite =
              s.kind === "pokemon"
                ? encounterSprite(
                    species.find((item) => item.AppId === s.species_id)?.Image,
                  )
                : null;
            return (
              <li key={s.id}>
                <span className="tabletop-library-icon">
                  {sprite ? (
                    <img src={sprite} alt="" />
                  ) : (
                    s.name.slice(0, 2).toUpperCase()
                  )}
                </span>
                <span>
                  {s.name}{" "}
                  <small>{s.kind === "trainer" ? "Trainer" : "Pokémon"}</small>
                </span>
                <button
                  disabled={disabled}
                  onClick={() => add(undefined, s)}
                  aria-label={`Add ${s.name} to the scene`}
                >
                  Add
                </button>
              </li>
            );
          })}
      </ul>
      <details className="tabletop-disclosure tabletop-token-advanced">
        <summary>Species, image and token options</summary>
        <label>
          Picture
          <select
            value={source}
            onChange={(event) => setSource(event.target.value as Source)}
          >
            <option value="character">A campaign character</option>
            <option value="species">A Pokémon species</option>
            <option value="image">An uploaded image</option>
          </select>
        </label>
        {source === "character" && (
          <label>
            Character
            <select
              value={sheetId}
              onChange={(event) => setSheetId(event.target.value)}
            >
              <option value="">Choose…</option>
              {characters.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name} ({s.kind === "trainer" ? "trainer" : "Pokémon"})
                </option>
              ))}
            </select>
          </label>
        )}
        {source === "character" && sheet?.kind === "trainer" && (
          <p className="tabletop-hint">
            Trainer tokens show initials. Upload an image to use a picture on
            the tabletop.
          </p>
        )}
        {source === "species" && (
          <>
            <label>
              Species
              <input
                type="search"
                placeholder="Search by name"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
              />
            </label>
            {chosenSpecies && (
              <p className="tabletop-hint">Chosen: {chosenSpecies.Name}</p>
            )}
            <ul className="tabletop-list">
              {matches.map((s) => (
                <li key={s.AppId}>
                  <button
                    className={s.AppId === speciesId ? "selected" : undefined}
                    onClick={() => setSpeciesId(s.AppId)}
                  >
                    {s.Name}
                  </button>
                  <button
                    disabled={disabled}
                    onClick={() => add(s)}
                    aria-label={`Add ${s.Name} to the scene`}
                  >
                    Add
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        {source === "image" && (
          <label>
            Image
            <input
              type="file"
              accept="image/png,image/jpeg,image/webp"
              disabled={disabled || uploading}
              onChange={async (event) => {
                const file = event.target.files?.[0];
                event.target.value = "";
                if (!file) return;
                setUploading(true);
                setProblem("");
                try {
                  setUpload(await uploadImage(file, false));
                } catch (e) {
                  setProblem(messageOf(e));
                } finally {
                  setUploading(false);
                }
              }}
            />
          </label>
        )}
        {source === "image" && upload && (
          <p className="tabletop-hint">
            Uploaded: {upload.width} × {upload.height} pixels.
          </p>
        )}
        {uploading && <p role="status">Uploading…</p>}
        {problem && <p className="tabletop-problem">{problem}</p>}
        <TokenFields
          campaign={campaign}
          label={label}
          setLabel={setLabel}
          labelPlaceholder={fallbackLabel || "Label"}
          size={size}
          setSize={setSize}
          owner={owner}
          setOwner={setOwner}
          ownerDefault={
            source === "character"
              ? "The character's owner"
              : "Nobody (GM only)"
          }
          hidden={hidden}
          setHidden={setHidden}
        />
        <button
          className="primary"
          disabled={disabled || !image}
          onClick={() => add()}
        >
          Add to the scene
        </button>
      </details>
    </section>
  );
}

function TokenEditor({
  campaign,
  scene,
  token,
  send,
  selectToken,
  disabled,
}: PanelProps & { scene: Scene; token: Token }) {
  const settings = token.settings;
  const [label, setLabel] = useState(settings.label);
  const [size, setSize] = useState(settings.size);
  const [owner, setOwner] = useState(settings.owner_id ?? "");
  const [hidden, setHidden] = useState(settings.hidden);
  return (
    <section>
      <h3>Token: {settings.label || "unnamed"}</h3>
      <TokenFields
        campaign={campaign}
        label={label}
        setLabel={setLabel}
        labelPlaceholder="Label"
        size={size}
        setSize={setSize}
        owner={owner}
        setOwner={setOwner}
        ownerDefault="Nobody (GM only)"
        hidden={hidden}
        setHidden={setHidden}
      />
      <div className="tabletop-row">
        <button
          disabled={disabled}
          onClick={() =>
            send({
              type: "update_token",
              scene_id: scene.id,
              token_id: token.id,
              token: {
                ...settings,
                label: label.trim().slice(0, 40),
                size,
                owner_id: owner || null,
                hidden,
              },
            })
          }
        >
          Save token
        </button>
        <button
          disabled={disabled}
          onClick={() => {
            send({
              type: "remove_token",
              scene_id: scene.id,
              token_id: token.id,
            });
            selectToken(null);
          }}
        >
          Remove
        </button>
      </div>
    </section>
  );
}

function TokenFields({
  campaign,
  label,
  setLabel,
  labelPlaceholder,
  size,
  setSize,
  owner,
  setOwner,
  ownerDefault,
  hidden,
  setHidden,
}: {
  campaign: Campaign;
  label: string;
  setLabel: (value: string) => void;
  labelPlaceholder: string;
  size: number;
  setSize: (value: number) => void;
  owner: string;
  setOwner: (value: string) => void;
  ownerDefault: string;
  hidden: boolean;
  setHidden: (value: boolean) => void;
}) {
  return (
    <>
      <label>
        Label
        <input
          maxLength={40}
          placeholder={labelPlaceholder}
          value={label}
          onChange={(event) => setLabel(event.target.value)}
        />
      </label>
      <label>
        Size (grid cells)
        <select
          value={size}
          onChange={(event) => setSize(Number(event.target.value))}
        >
          {[1, 2, 3, 4, 5, 6].map((n) => (
            <option key={n} value={n}>
              {n} × {n}
            </option>
          ))}
        </select>
      </label>
      <label>
        Moved by
        <select
          value={owner}
          onChange={(event) => setOwner(event.target.value)}
        >
          <option value="">{ownerDefault}</option>
          {tokenOwners(campaign).map((player) => (
            <option key={player.id} value={player.id}>
              {player.name}
            </option>
          ))}
        </select>
      </label>
      <label className="tabletop-check">
        <input
          type="checkbox"
          checked={hidden}
          onChange={(event) => setHidden(event.target.checked)}
        />
        Hidden from players
      </label>
    </>
  );
}

function messageOf(e: unknown): string {
  if (typeof e === "object" && e !== null && "message" in e)
    return String((e as { message: unknown }).message);
  return String(e);
}
