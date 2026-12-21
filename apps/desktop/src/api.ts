import type { PointTransferRequest } from "./bindings/PointTransferRequest";
import type { PointTransferResult } from "./bindings/PointTransferResult";
import type { CompendiumDetail } from "./bindings/CompendiumDetail";
import { invoke, isTauri, type InvokeArgs } from "@tauri-apps/api/core";
import type { TableOp } from "./bindings/TableOp";
import type { LiveOp } from "./bindings/LiveOp";
import type { ImageInfo } from "./bindings/ImageInfo";
import type { ImageUsage } from "./bindings/ImageUsage";
import type { ImageCleanup } from "./bindings/ImageCleanup";
import type { SavedCampaign } from "./bindings/SavedCampaign";
import type { Campaign } from "./bindings/Campaign";
import type { Command } from "./bindings/Command";
import type { KnownServer } from "./bindings/KnownServer";
import type { AccountRequest } from "./bindings/AccountRequest";
import type { ServerMessage } from "./bindings/ServerMessage";
import type { AppError } from "./bindings/AppError";
import type {
  Catalog,
  CatalogKind,
  CatalogRecord,
  CatalogPage,
} from "./catalog";
import type { WorkflowRequest } from "./bindings/WorkflowRequest";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
import type { TrainingEncounter } from "./bindings/TrainingEncounter";
import type { CapturePreview } from "./bindings/CapturePreview";
export const desktop = isTauri();
export async function call<T>(name: string, args: InvokeArgs = {}): Promise<T> {
  if (!desktop)
    throw {
      code: "desktop",
      message: "Open the desktop app to save sheets or connect to rooms.",
      conflicts: [],
    } satisfies AppError;
  return invoke<T>(name, args);
}
export const api = {
  previewBattleAction: (
    campaign: Campaign,
    action: import("./bindings/Action").Action,
  ) =>
    call<import("./bindings/ActionPreview").ActionPreview>(
      "preview_battle_action",
      { campaign, action },
    ),
  previewCampaignPointTransfer: (
    campaign: Campaign,
    request: PointTransferRequest,
  ) =>
    call<PointTransferResult>("preview_campaign_point_transfer", {
      campaign,
      request,
    }),
  compendiumDetail: (kind: CatalogKind, id: string) =>
    catalogCall<CompendiumDetail | null>("compendium_detail", { kind, id }),
  encounterHabitats: () =>
    call<
      {
        habitat_id: string;
        habitat: string;
        description: string;
        pokemon_count: number;
      }[]
    >("encounter_habitats"),
  encounterPool: (
    habitat: string,
    query = "",
    offset = 0,
    habitatIds?: string[],
    limit?: number,
  ) =>
    call<{
      entries: (Catalog["species"][number] & {
        habitat_provenance: { conditions: string };
      })[];
      total: number;
    }>("encounter_pool", {
      habitat,
      query,
      offset,
      ...(habitatIds ? { habitatIds } : {}),
      ...(limit === undefined ? {} : { limit }),
    }),
  generateEncounter: (
    campaignId: string,
    trainerId: string,
    habitat: string,
    rank: string,
    size: number,
    seed: string,
    habitatIds?: string[],
  ) =>
    call<TrainingEncounter>("generate_encounter", {
      campaignId,
      trainerId,
      habitat,
      rank,
      size,
      seed,
      ...(habitatIds ? { habitatIds } : {}),
    }),
  encounterDrafts: () => call<TrainingEncounter[]>("encounter_drafts"),
  saveEncounterDraft: (campaign: Campaign, encounter: TrainingEncounter) =>
    call<void>("save_encounter_draft", { campaign, encounter }),
  deleteEncounterDraft: (encounterId: string) =>
    call<void>("delete_encounter_draft", { encounterId }),
  previewCapture: (
    campaign: Campaign,
    encounter: TrainingEncounter,
    individualId: string,
    trainerId: string,
    edited: WorkflowRequest | null = null,
  ) =>
    call<CapturePreview>("preview_capture", {
      campaign,
      encounter,
      individualId,
      trainerId,
      edited,
    }),
  previewCampaignWorkflow: (campaign: Campaign, request: WorkflowRequest) =>
    call<WorkflowPreview>("preview_campaign_workflow", { campaign, request }),
  installPlayerId: () => call<string>("install_player_id"),
  /** Why the app could not open its data, if it could not. */
  startupProblem: () => call<AppError | null>("startup_problem"),
  /** Campaign views saved on this computer that it may still read. */
  savedCampaigns: () => call<SavedCampaign[]>("saved_campaigns"),
  /** Deletes one saved campaign view; returns the campaigns deleted. */
  deleteSavedCampaign: (campaignId: string) =>
    call<string[]>("delete_saved_campaign", { campaignId }),
  /** Each library character's status: campaign, local changes, moved. */
  /** Records library characters as moved into a campaign for good. */
  catalog: () => catalogCall<Catalog>("get_catalog"),
  catalogEntry: <T extends CatalogRecord>(kind: CatalogKind, id: string) =>
    catalogCall<T | null>("catalog_entry", { kind, id }),
  searchCatalog: (
    kind: CatalogKind,
    query: string,
    typeFilter: string,
    offset = 0,
  ) =>
    catalogCall<CatalogPage>("search_catalog", {
      kind,
      query,
      typeFilter,
      offset,
    }),
  campaigns: () => call<Campaign[]>("list_campaigns"),
  join: (address: string, token: string) =>
    call<Campaign>("join_room", { request: { address, token } }),
  leave: () => call<void>("leave_room"),
  retryRoom: () => call<void>("retry_room"),
  /** Servers this install is signed in to. */
  servers: () => call<KnownServer[]>("list_servers"),
  /** Drops this install's sign-in; the device stays valid on the server. */
  forgetServer: (address: string) =>
    call<string[]>("forget_server", { address }),
  serverAccount: (address: string, request: AccountRequest) =>
    call<ServerMessage>("server_account", { address, request }),
  /** Opens a campaign the signed-in account belongs to, without a token. */
  openServerCampaign: (address: string, campaignId: string) =>
    call<Campaign>("open_server_campaign", { address, campaignId }),
  /** The player this install acts as in each joined campaign. */
  campaignPlayers: () => call<Record<string, string>>("campaign_players"),
  command: (
    command: Command & {
      dice_appearance?: import("./diceAppearance").DiceAppearance | null;
    },
  ) => call<Campaign>("room_command", { command }),
  /** Older campaign history from the open campaign's server. */
  campaignHistory: async (before: number | null, limit: number) => {
    const reply = await call<ServerMessage>("campaign_history", {
      before,
      limit,
    });
    if (reply.type !== "history") throw new Error("Unexpected reply");
    return reply;
  },
  /** One character's history, newest first; owner and GM only. */
  characterHistory: async (
    sheetId: string,
    before: number | null,
    limit: number,
  ) => {
    const reply = await call<ServerMessage>("character_history", {
      sheetId,
      before,
      limit,
    });
    if (reply.type !== "character_history") throw new Error("Unexpected reply");
    return reply;
  },
  /**
   * Sends a saved tabletop change. Resolves to the request ID that its
   * `table_accepted` or `table_failed` room message carries; the new view
   * arrives as a `table` room message.
   */
  tableSend: (op: TableOp) => call<string>("table_send", { op }),
  /** A drag or a ping; dropped while disconnected. */
  tableLive: (op: LiveOp) => call<void>("table_live", { op }),
  /** Asks for this player's tabletop view (a `table` room message). */
  tableRefresh: () => call<void>("table_refresh"),
  /** Uploads a prepared image to the open campaign; the GM only. */
  tableUpload: (bytes: Uint8Array) => call<ImageInfo>("table_upload", bytes),
  tableImageUsage: () => call<ImageUsage>("table_image_usage"),
  tablePresence: (campaignId: string) => call<string[]>("table_presence", { campaignId }),
  tableCleanupImages: (campaignId: string, hashes: string[]) =>
    call<ImageCleanup>("table_cleanup_images", { campaignId, hashes }),
  /**
   * One of the open campaign's tabletop images as a `blob:` URL. Revoke it
   * with `URL.revokeObjectURL` once it is no longer shown.
   */
  tableImage: async (hash: string) => {
    const bytes = await call<ArrayBuffer>("table_image", { hash });
    return URL.createObjectURL(new Blob([bytes]));
  },
};
export function errorOf(value: unknown): AppError {
  if (typeof value === "object" && value !== null && "message" in value)
    return {
      code: "error",
      conflicts: [],
      ...value,
      message: String(value.message),
    } as AppError;
  return { code: "error", message: String(value), conflicts: [] };
}

// Development browser preview uses the same SQLite file through Vite's local API.
async function catalogCall<T>(
  name: string,
  args: Record<string, unknown> = {},
): Promise<T> {
  if (desktop) return call<T>(name, args);
  const response = await fetch(
    `/__catalog/${name}?${new URLSearchParams(Object.entries(args).map(([k, v]) => [k, String(v)]))}`,
  );
  if (!response.ok)
    throw new Error(
      "Catalog unavailable. Open the desktop app or development preview.",
    );
  return response.json();
}
