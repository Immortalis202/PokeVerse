export type HabitatPokemon = {
  AppId: string;
  Name: string;
  Image: string;
  Type1?: string;
  Type2?: string;
};
export type HabitatPokemonPage = { entries: HabitatPokemon[]; total: number };
export const HABITAT_PAGE_SIZE = 32;

export function createHabitatPageCache(
  fetchPage: (
    habitat: string,
    offset: number,
    limit: number,
    query: string,
  ) => Promise<HabitatPokemonPage>,
  maxPages = 48,
) {
  let catalogHash: string | undefined;
  const pages = new Map<string, HabitatPokemonPage>();
  const requests = new Map<string, Promise<HabitatPokemonPage>>();
  return {
    get(
      hash: string,
      habitat: string,
      offset: number,
      query = "",
    ): Promise<HabitatPokemonPage> {
      if (catalogHash !== hash) {
        catalogHash = hash;
        pages.clear();
        requests.clear();
      }
      const key = JSON.stringify([habitat, query, offset]);
      const cached = pages.get(key);
      if (cached) {
        pages.delete(key);
        pages.set(key, cached);
        return Promise.resolve(cached);
      }
      const pending = requests.get(key);
      if (pending) return pending;
      const request = fetchPage(habitat, offset, HABITAT_PAGE_SIZE, query)
        .then((page) => {
          if (catalogHash === hash && requests.get(key) === request) {
            pages.set(key, page);
            while (pages.size > maxPages)
              pages.delete(pages.keys().next().value!);
          }
          return page;
        })
        .finally(() => {
          if (requests.get(key) === request) requests.delete(key);
        });
      requests.set(key, request);
      return request;
    },
  };
}

export function habitatVirtualWindow(
  scrollTop: number,
  height: number,
  columns: number,
  total: number,
) {
  const rowHeight = 136;
  const rows = Math.ceil(total / columns);
  const firstRow = Math.max(0, Math.floor(scrollTop / rowHeight) - 2);
  const lastRow = Math.min(
    rows,
    Math.ceil((scrollTop + height) / rowHeight) + 2,
  );
  return {
    start: Math.min(total, firstRow * columns),
    end: Math.min(total, lastRow * columns),
    height: rows * rowHeight,
    rowHeight,
  };
}
