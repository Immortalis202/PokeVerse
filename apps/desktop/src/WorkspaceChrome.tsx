import {
  BookOpen,
  Users,
  Radio,
  Swords,
  History,
  Settings,
  Leaf,
  Shield,
  House,
  Dice5,
  Map,
  NotebookPen,
  MapIcon,
} from "lucide-react";
import type { Campaign } from "./bindings/Campaign";
import { connectionLabel, type Connection } from "./ConnectionBanner";

const pages = [
  { name: "Library", icon: Users },
  { name: "Compendium", icon: BookOpen },
  { name: "Room", icon: Radio },
  { name: "Campaign", icon: Map },
  { name: "Journal", icon: NotebookPen },
  { name: "Battle", icon: Swords },
  { name: "Tabletop", icon: MapIcon },
  { name: "Training encounters", icon: Leaf },
  { name: "History", icon: History },
  { name: "Settings", icon: Settings },
];

export function WorkspaceRail({
  page,
  navigate,
  connected,
  desktop,
  isGm,
}: {
  page: string;
  navigate: (page: string) => void;
  connected: boolean;
  desktop: boolean;
  isGm?: boolean;
}) {
  const item = ({ name, icon: Icon }: (typeof pages)[number]) => (
    <button
      type="button"
      key={name}
      className={`rail-button ${page === name ? "selected" : ""}`}
      aria-label={name}
      aria-current={page === name ? "page" : undefined}
      onClick={() => navigate(name)}
    >
      {name === "Training encounters" && page === "Battle" ? (
        <Dice5 size={20} aria-hidden="true" />
      ) : (
        <Icon size={20} aria-hidden="true" />
      )}
      {name === "Room" && connected && (
        <span className="dot online" aria-hidden="true" />
      )}
      <span className="rail-tooltip" aria-hidden="true">
        {name}
      </span>
    </button>
  );
  return (
    <aside className="sidebar">
      <button
        type="button"
        className="brand-mark rail-button"
        aria-label="PokeVerse — Library"
        onClick={() => navigate("Library")}
      >
        P
        <span className="rail-tooltip" aria-hidden="true">
          PokeVerse · v0.102.0
        </span>
      </button>
      <nav aria-label="Workspace">
        <button
          type="button"
          className="rail-button battle-rail-home"
          aria-label="Home — Library"
          onClick={() => navigate("Library")}
        >
          <House size={20} aria-hidden="true" />
          <span className="rail-tooltip" aria-hidden="true">
            Home · Library
          </span>
        </button>
        {pages
          .filter(
            (p) => p.name !== "Settings" && (p.name !== "Campaign" || isGm),
          )
          .map(item)}
      </nav>
      <div className="sidebar-bottom">
        <div
          className="rail-local"
          role="img"
          aria-label={
            desktop
              ? "Compendium and saved campaigns available offline"
              : "Browser preview"
          }
        >
          <Shield size={18} aria-hidden="true" />
        </div>
        <nav aria-label="Preferences">{item(pages[pages.length - 1]!)}</nav>
      </div>
    </aside>
  );
}

export function WorkspaceToolbar({
  page,
  campaign,
  playerId,
  connection,
  offlineView = false,
  avatar,
  libraryHeading,
  actions,
}: {
  page: string;
  campaign: Campaign | null;
  playerId: string;
  connection: Connection;
  /** A saved campaign opened without connecting: read-only. */
  offlineView?: boolean;
  avatar: string;
  libraryHeading?: import("react").ReactNode;
  actions?: import("react").ReactNode;
}) {
  const connected = !offlineView && connection?.state === "connected";
  return (
    <header className={libraryHeading ? "topbar topbar-library" : "topbar"}>
      <div className="workspace-heading">
        <strong className="toolbar-brand">PokeVerse</strong>
        <span className="toolbar-divider" />
        <span className="toolbar-page">{page}</span>
        {libraryHeading && (
          <div className="toolbar-library-heading">{libraryHeading}</div>
        )}
        {campaign && (
          <span className="toolbar-campaign" title={campaign.name}>
            {campaign.name}
          </span>
        )}
      </div>
      <div className="toolbar-status">
        {actions}
        {campaign && (
          <div className="toolbar-roles" aria-label="Your room roles">
            {campaign.host_id === playerId && (
              <span className="role-badge">Host</span>
            )}
            {campaign.gm_id === playerId && (
              <span className="role-badge">GM</span>
            )}
            {campaign.host_id !== playerId && campaign.gm_id !== playerId && (
              <span className="role-badge">Player</span>
            )}
          </div>
        )}
        <span
          className={`connection-status ${campaign ? (connected ? "connected" : "paused") : "local"}`}
          role="status"
        >
          <span
            className={`dot ${connected || !campaign ? "online" : ""}`}
            aria-hidden="true"
          />
          {campaign
            ? connectionLabel(connection, offlineView)
            : "Offline ready"}
        </span>
        <div className="avatar" aria-hidden="true">
          {avatar}
        </div>
      </div>
    </header>
  );
}
