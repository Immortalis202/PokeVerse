export type SceneFolder = { id: string; name: string; collapsed: boolean };
export type SceneFolders = {
  folders: SceneFolder[];
  assignments: Record<string, string>;
};
export const emptySceneFolders = (): SceneFolders => ({
  folders: [],
  assignments: {},
});
export const sceneFoldersKey = (campaignId: string, gmId: string) =>
  `tabletop-folders:${JSON.stringify([campaignId, gmId])}`;
export function folderNameAvailable(
  name: string,
  folders: readonly SceneFolder[],
  exceptId = "",
): boolean {
  const normal = name.trim().toLocaleLowerCase();
  return (
    !!normal &&
    normal !== "unfiled" &&
    !folders.some(
      (folder) =>
        folder.id !== exceptId &&
        folder.name.trim().toLocaleLowerCase() === normal,
    )
  );
}

/** Treat local data as untrusted and recover a usable partial state. */
export function parseSceneFolders(raw: string | null): SceneFolders {
  try {
    const data: unknown = JSON.parse(raw ?? "null");
    if (!data || typeof data !== "object") return emptySceneFolders();
    const value = data as Record<string, unknown>;
    const ids = new Set<string>();
    const names = new Set<string>(["unfiled"]);
    const folders = (Array.isArray(value.folders) ? value.folders : []).flatMap(
      (f: unknown) => {
        if (!f || typeof f !== "object") return [];
        const item = f as Record<string, unknown>;
        if (
          typeof item.id !== "string" ||
          !item.id ||
          item.id.length > 100 ||
          ids.has(item.id) ||
          typeof item.name !== "string" ||
          !item.name.trim() ||
          item.name.length > 60
        )
          return [];
        ids.add(item.id);
        const base = item.name.trim();
        let name = base,
          suffix = 2;
        while (names.has(name.toLocaleLowerCase())) {
          const ending = ` (${suffix++})`;
          name = base.slice(0, 60 - ending.length) + ending;
        }
        names.add(name.toLocaleLowerCase());
        return [{ id: item.id, name, collapsed: item.collapsed === true }];
      },
    );
    const rawAssignments =
      value.assignments &&
      typeof value.assignments === "object" &&
      !Array.isArray(value.assignments)
        ? Object.entries(value.assignments)
        : [];
    const assignments = Object.fromEntries(
      rawAssignments.filter(
        ([scene, folder]) =>
          scene.length > 0 &&
          scene.length <= 100 &&
          typeof folder === "string" &&
          ids.has(folder),
      ),
    );
    return { folders, assignments };
  } catch {
    return emptySceneFolders();
  }
}
export function readSceneFolders(
  storage: Pick<Storage, "getItem">,
  key: string,
): SceneFolders {
  try {
    return parseSceneFolders(storage.getItem(key));
  } catch {
    return emptySceneFolders();
  }
}
export function cleanSceneFolders(
  state: SceneFolders,
  sceneIds: ReadonlySet<string>,
): SceneFolders {
  const entries = Object.entries(state.assignments).filter(([id]) =>
    sceneIds.has(id),
  );
  return entries.length === Object.keys(state.assignments).length
    ? state
    : { ...state, assignments: Object.fromEntries(entries) };
}
export function removeSceneFolder(
  state: SceneFolders,
  folderId: string,
): SceneFolders {
  return {
    folders: state.folders.filter((folder) => folder.id !== folderId),
    assignments: Object.fromEntries(
      Object.entries(state.assignments).filter(([, id]) => id !== folderId),
    ),
  };
}
export function moveSceneToFolder(
  state: SceneFolders,
  sceneId: string,
  folderId: string,
): SceneFolders {
  const assignments = { ...state.assignments };
  if (state.folders.some((folder) => folder.id === folderId))
    assignments[sceneId] = folderId;
  else delete assignments[sceneId];
  return { ...state, assignments };
}
