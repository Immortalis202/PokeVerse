import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import ConnectionBanner, {
  connectionLabel,
  connectionNotice,
  type Connection,
} from "./ConnectionBanner";

const status = (state: NonNullable<Connection>): Connection => state;
const connected = status({ state: "connected", message: "", cleared: [] });
const reconnecting = (retry_at: number) =>
  status({
    state: "reconnecting",
    attempt: 3,
    retry_at,
    message: "Server unavailable; battle paused.",
    cleared: [],
  });
const withdrawn = (code: string) =>
  status({ state: "withdrawn", code, message: "Signed out", cleared: [] });
const incompatible = (differs: string[]) =>
  status({
    state: "incompatible",
    differs,
    message: "The server runs protocol 116 (this app: 115)",
    cleared: [],
  });
const view = { revision: 412, updated: 0, now: 100_000 };

describe("connection notices", () => {
  it("are absent while connected", () => {
    expect(connectionNotice(connected, false, view)).toBeNull();
  });

  it("count down to the next reconnect attempt", () => {
    expect(connectionNotice(reconnecting(107_500), false, view)).toBe(
      "Server unavailable; battle paused. Reconnecting (attempt 3, next try in 8 s). Read-only, showing revision 412, last update unknown.",
    );
    expect(connectionNotice(reconnecting(100_000), false, view)).toContain(
      "(attempt 3, trying now…)",
    );
  });

  it("say why access ended", () => {
    expect(connectionNotice(withdrawn("revoked"), false, view)).toContain(
      "signed out of the server",
    );
    expect(connectionNotice(withdrawn("not_member"), false, view)).toContain(
      "no longer a member",
    );
  });

  it("name what differs on an incompatible server", () => {
    const notice = connectionNotice(
      incompatible(["protocol", "engine"]),
      false,
      view,
    );
    expect(notice).toContain(
      "This app and the server use a different protocol and rules engine, so it cannot reconnect.",
    );
    expect(notice).toContain("the server needs updating");
    expect(notice).toContain("showing revision 412");
    // Older servers do not say what differs.
    expect(connectionNotice(incompatible([]), false, view)).toContain(
      "This app and the server run different versions",
    );
  });

  it("are read-only for a saved copy viewed offline", () => {
    expect(connectionNotice(null, true, view)).toBe(
      "Offline: read-only, last update unknown. Reconnect to make changes.",
    );
  });
});

describe("connection labels", () => {
  it("name every state", () => {
    expect(connectionLabel(connected, false)).toBe("Connected");
    expect(
      connectionLabel(
        status({ state: "connecting", message: "", cleared: [] }),
        false,
      ),
    ).toBe("Connecting…");
    expect(connectionLabel(reconnecting(0), false)).toBe("Reconnecting…");
    expect(connectionLabel(withdrawn("revoked"), false)).toBe("Signed out");
    expect(connectionLabel(withdrawn("removed"), false)).toBe("Removed");
    expect(connectionLabel(incompatible(["catalog"]), false)).toBe(
      "Update needed",
    );
    expect(connectionLabel(null, true)).toBe("Offline · read-only");
  });
});

describe("connection banner", () => {
  const render = (connection: Connection, offlineView = false) =>
    renderToStaticMarkup(
      <ConnectionBanner
        connection={connection}
        offlineView={offlineView}
        revision={412}
        updated={0}
        busy={false}
        onRetry={() => {}}
        onLeave={() => {}}
      />,
    );

  it("offers Try now while reconnecting or stopped by an incompatible server", () => {
    expect(render(reconnecting(Date.now() + 8000))).toContain("Try now");
    expect(render(incompatible(["catalog"]))).toContain("Try now");
    expect(render(incompatible(["catalog"]))).not.toContain("Leave room");
  });

  it("offers leaving once access ended", () => {
    const html = render(withdrawn("removed"));
    expect(html).toContain("Leave room");
    expect(html).not.toContain("Try now");
  });

  it("shows nothing while connected, and no actions offline", () => {
    expect(render(connected)).toBe("");
    const offline = render(null, true);
    expect(offline).toContain("Offline: read-only");
    expect(offline).not.toContain("<button");
  });
});
