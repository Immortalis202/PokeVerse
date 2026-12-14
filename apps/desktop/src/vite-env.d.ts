/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** The server this build connects to by default (apps/desktop/.env). */
  readonly VITE_DEFAULT_SERVER?: string;
}
