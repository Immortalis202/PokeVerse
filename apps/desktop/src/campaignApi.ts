import { call } from "./api";

export type WorkspaceKind =
  | "run"
  | "note"
  | "npc"
  | "enemy"
  | "encounter"
  | "handout"
  | "personal"
  | "shared"
  | "directed";
export type WorkspaceRecord = {
  id: string;
  revision: number;
  kind: WorkspaceKind;
  title: string;
  body: string;
  archived: boolean;
  author_id: string;
};
export type WorkspaceRequest = {
  operation: "list" | "put";
  campaign_id: string;
  id: string;
  revision: number;
  kind: WorkspaceKind;
  title: string;
  body: string;
  archived: boolean;
  operation_id: string;
};
export async function campaignWorkspace<
  T = {
    type: "workspace_result";
    records: WorkspaceRecord[];
    recipient_ids?: string[];
  },
>(request: WorkspaceRequest): Promise<T> {
  return call<T>("campaign_workspace", { request });
}
export function workspaceList(campaign_id: string) {
  return campaignWorkspace({
    operation: "list",
    campaign_id,
    id: "",
    revision: 0,
    kind: "note",
    title: "",
    body: "",
    archived: false,
    operation_id: "",
  });
}
