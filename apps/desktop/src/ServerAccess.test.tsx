import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import {
  PairDevice,
  ServerCard,
  remaining,
  withdrawnNotice,
} from "./ServerAccess";
import type { AccountView } from "./bindings/AccountView";
import type { KnownServer } from "./bindings/KnownServer";

const server: KnownServer = {
  address: "wss://pokeverse.example.com/room",
  player_id: "player-1",
};
const account: AccountView = {
  player_id: "player-1",
  display_name: "Ash",
  admin: false,
  device_id: "phone",
  campaigns: [
    { id: "c1", name: "Official", gm: true },
    { id: "c2", name: "Testing", gm: false },
  ],
  devices: [
    {
      id: "phone",
      name: "Phone",
      created_at: 1,
      last_seen_at: 2,
      revoked_at: null,
    },
    {
      id: "laptop",
      name: "Laptop",
      created_at: 3,
      last_seen_at: 4,
      revoked_at: null,
    },
    {
      id: "old",
      name: "Old PC",
      created_at: 5,
      last_seen_at: 6,
      revoked_at: 7,
    },
  ],
};
const noop = () => {};
const card = (props: Partial<Parameters<typeof ServerCard>[0]> = {}) =>
  renderToStaticMarkup(
    <ServerCard
      server={server}
      account={account}
      error={null}
      pairing={null}
      now={100}
      busy={false}
      localPlayerId="player-1"
      onOpen={noop}
      onRefresh={noop}
      onCreateCode={noop}
      onRevoke={noop}
      onRename={noop}
      onForget={noop}
      {...props}
    />,
  );

describe("signed-in server cards", () => {
  it("lists the account's campaigns with the GM role and an Open button", () => {
    const html = card();
    expect(html).toContain("Signed in as Ash");
    expect(html).toContain("Official");
    expect(html).toContain("You are the GM");
    expect(html).toContain("Testing");
    expect(html.match(/>Open</g)).toHaveLength(2);
    expect(html).not.toContain("paired:");
  });
  it("marks this device and offers sign-out only for other active devices", () => {
    const html = card();
    expect(html).toContain("This device");
    // Laptop can be signed out; the phone (this device) and the already
    // signed-out PC cannot.
    expect(html.match(/>Sign out</g)).toHaveLength(1);
    expect(html).toContain("Signed out ");
  });
  it("keeps the last active device", () => {
    const html = card({
      account: {
        ...account,
        devices: account.devices.filter((d) => d.id !== "laptop"),
      },
    });
    expect(html).not.toContain(">Sign out<");
  });
  it("says when this install plays as a paired account", () => {
    expect(card({ localPlayerId: "install-own-id" })).toContain(
      "paired: this install plays as that account here",
    );
  });
  it("shows a pairing code until it expires", () => {
    const live = card({ pairing: { code: "ABCD-2345", expiresAt: 700 } });
    expect(live).toContain("ABCD-2345");
    expect(live).toContain("Expires in 10:00");
    expect(live).toContain("Copy");
    const expired = card({ pairing: { code: "ABCD-2345", expiresAt: 50 } });
    expect(expired).toContain("Expired");
    expect(expired).not.toContain("Copy");
  });
  it("guides a signed-out device instead of listing campaigns", () => {
    const html = card({
      error: { code: "revoked", message: "signed out", conflicts: [] },
    });
    expect(html).toContain("Pair it again from a");
    expect(html).not.toContain(">Open<");
    expect(html).toContain("Forget this server");
  });
});

describe("pairing this device", () => {
  it("asks for the server, the code and a device name", () => {
    const html = renderToStaticMarkup(
      <PairDevice servers={[]} busy={false} onPair={noop} />,
    );
    expect(html).toContain("Pairing code");
    expect(html).toContain("Name for this device");
    expect(html).not.toContain("already signed in");
  });
});

describe("helpers", () => {
  it("formats the time left on a code", () => {
    expect(remaining(165, 100)).toBe("Expires in 1:05");
    expect(remaining(100, 100)).toBe("Expired");
  });
  it("explains why reconnecting stopped", () => {
    expect(withdrawnNotice("revoked")).toContain("pair it again");
    expect(withdrawnNotice("removed")).toContain("no longer a member");
    expect(withdrawnNotice("not_member")).toContain("no longer a member");
    expect(withdrawnNotice(null)).toBeNull();
    expect(withdrawnNotice("timeout")).toBeNull();
  });
});
