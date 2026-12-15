import { useCallback, useEffect, useState } from "react";
import { Copy, KeyRound, RefreshCw, Server } from "lucide-react";
import { api, errorOf } from "./api";
import ServerAddressField from "./ServerAddressField";
import { defaultServer, serverName } from "./server";
import type { AccountView } from "./bindings/AccountView";
import type { AppError } from "./bindings/AppError";
import type { KnownServer } from "./bindings/KnownServer";

/** A pairing code this install created, shown until it expires. */
export type PairingCode = { code: string; expiresAt: number };

/** Seconds since the Unix epoch. */
const nowSeconds = () => Math.floor(Date.now() / 1000);

export function remaining(expiresAt: number, now: number) {
  const left = expiresAt - now;
  if (left <= 0) return "Expired";
  const minutes = Math.floor(left / 60);
  const seconds = String(left % 60).padStart(2, "0");
  return `Expires in ${minutes}:${seconds}`;
}

function when(seconds: number) {
  return new Date(seconds * 1000).toLocaleString();
}

/**
 * Why the room stopped reconnecting, for the connection notice, or `null`
 * while reconnecting may still succeed.
 */
export function withdrawnNotice(code: string | null | undefined) {
  switch (code) {
    case "revoked":
      return "This device was signed out of the server. Leave the room; pair it again from a signed-in device to come back.";
    case "removed":
    case "not_member":
      return "You are no longer a member of this campaign. Leave the room; ask the GM for an invitation to come back.";
    default:
      return null;
  }
}

/** One signed-in server: its campaigns, then the account and its devices. */
export function ServerCard({
  server,
  account,
  error,
  pairing,
  now,
  busy,
  localPlayerId,
  onOpen,
  onRefresh,
  onCreateCode,
  onRevoke,
  onRename,
  onForget,
}: {
  server: KnownServer;
  account: AccountView | null;
  error: AppError | null;
  pairing: PairingCode | null;
  now: number;
  busy: boolean;
  localPlayerId: string;
  onOpen: (campaignId: string) => void;
  onRefresh: () => void;
  onCreateCode: () => void;
  onRevoke: (deviceId: string) => void;
  onRename: (name: string) => void;
  onForget: () => void;
}) {
  const [confirming, setConfirming] = useState<string | null>(null);
  const [name, setName] = useState(account?.display_name ?? "");
  useEffect(
    () => setName(account?.display_name ?? ""),
    [account?.display_name],
  );
  const signedOut = error?.code === "revoked";
  const active = account?.devices.filter((d) => d.revoked_at === null) ?? [];
  const confirm = (key: string, action: () => void) => {
    if (confirming === key) {
      setConfirming(null);
      action();
    } else setConfirming(key);
  };
  return (
    <div className="panel server-card">
      <div className="section-head">
        <div>
          <span className="eyebrow">SERVER</span>
          <h3>{server.address}</h3>
          <p className="muted">
            {account
              ? `Signed in as ${account.display_name || account.player_id}`
              : `Player ${server.player_id}`}
            {server.player_id !== localPlayerId &&
              " · paired: this install plays as that account here"}
          </p>
        </div>
        <button disabled={busy} onClick={onRefresh}>
          <RefreshCw size={15} /> Refresh
        </button>
      </div>
      {signedOut ? (
        <p className="notice">
          This device was signed out of this server. Pair it again from a
          signed-in device, or forget the server on this install.
        </p>
      ) : (
        error && (
          <p className="notice">{error.message} Use Refresh to try again.</p>
        )
      )}
      {account && !signedOut && (
        <>
          {account.campaigns.length === 0 && (
            <p className="muted">
              This account has not joined a campaign on this server yet. Use an
              invitation below.
            </p>
          )}
          {account.campaigns.map((c) => (
            <div className="list-row" key={c.id}>
              <div>
                <strong>{c.name}</strong>
                <small>{c.gm ? "You are the GM" : "Player"}</small>
              </div>
              <button
                className="primary"
                disabled={busy}
                onClick={() => onOpen(c.id)}
              >
                Open
              </button>
            </div>
          ))}
          <details>
            <summary>Account & devices</summary>
            <label>
              Display name
              <div className="inline">
                <input
                  value={name}
                  maxLength={40}
                  placeholder="Shown to the server's administrators"
                  onChange={(e) => setName(e.target.value)}
                />
                <button
                  disabled={
                    busy || name.trim() === (account.display_name ?? "")
                  }
                  onClick={() => onRename(name)}
                >
                  Save
                </button>
              </div>
            </label>
            <h4>Devices</h4>
            {account.devices.map((d) => {
              const current = d.id === account.device_id;
              return (
                <div className="list-row" key={d.id}>
                  <div>
                    <strong>{d.name}</strong>
                    <small>
                      {d.revoked_at !== null
                        ? `Signed out ${when(d.revoked_at)}`
                        : d.last_seen_at !== null
                          ? `Last seen ${when(d.last_seen_at)}`
                          : "Not seen yet"}
                    </small>
                  </div>
                  {current ? (
                    <span className="pill">This device</span>
                  ) : (
                    d.revoked_at === null && (
                      <button
                        disabled={busy || active.length <= 1}
                        onClick={() =>
                          confirm(`revoke:${d.id}`, () => onRevoke(d.id))
                        }
                      >
                        {confirming === `revoke:${d.id}`
                          ? "Confirm sign-out"
                          : "Sign out"}
                      </button>
                    )
                  )}
                </div>
              );
            })}
            <div className="pairing">
              <p className="muted">
                To use this account on another computer, create a pairing code
                here and enter it there within ten minutes.
              </p>
              {pairing && (
                <div className="inline">
                  <code aria-label="Pairing code">{pairing.code}</code>
                  <small>{remaining(pairing.expiresAt, now)}</small>
                  {pairing.expiresAt > now && (
                    <button
                      onClick={() =>
                        navigator.clipboard.writeText(pairing.code)
                      }
                    >
                      <Copy size={15} /> Copy
                    </button>
                  )}
                </div>
              )}
              <button disabled={busy} onClick={onCreateCode}>
                <KeyRound size={15} />{" "}
                {pairing ? "Create a new code" : "Create pairing code"}
              </button>
            </div>
          </details>
        </>
      )}
      <div className="inline">
        <button disabled={busy} onClick={() => confirm("forget", onForget)}>
          {confirming === "forget"
            ? "Confirm: forget on this install"
            : "Forget this server"}
        </button>
        {confirming === "forget" && (
          <small className="muted">
            Only this install forgets the sign-in, and it deletes this server's
            saved campaigns from this computer. To block this device, sign it
            out from another device first.
          </small>
        )}
      </div>
    </div>
  );
}

/** Adds this install to an account with a pairing code. */
export function PairDevice({
  servers,
  busy,
  onPair,
}: {
  servers: KnownServer[];
  busy: boolean;
  onPair: (address: string, code: string, deviceName: string) => void;
}) {
  const [address, setAddress] = useState(defaultServer);
  const [code, setCode] = useState("");
  const [deviceName, setDeviceName] = useState("");
  const known = servers.some((s) => s.address === address.trim());
  return (
    <div className="panel">
      <KeyRound size={26} />
      <h2>Pair this device</h2>
      <p className="muted">
        Already playing on another computer? Create a pairing code there
        (Account & devices), then enter it here.
      </p>
      <ServerAddressField value={address} onChange={setAddress} />
      <label>
        Pairing code
        <input
          placeholder="ABCD-2345"
          value={code}
          autoComplete="off"
          onChange={(e) => setCode(e.target.value)}
        />
      </label>
      <label>
        Name for this device
        <input
          placeholder="Laptop"
          maxLength={60}
          value={deviceName}
          onChange={(e) => setDeviceName(e.target.value)}
        />
      </label>
      {known && (
        <p className="notice">
          This install is already signed in to that server. Pairing switches it
          to the account that created the code.
        </p>
      )}
      <button
        className="primary"
        disabled={busy || !address.trim() || !code.trim() || !deviceName.trim()}
        onClick={() => onPair(address.trim(), code, deviceName)}
      >
        Pair device
      </button>
    </div>
  );
}

type CardState = {
  account: AccountView | null;
  error: AppError | null;
  pairing: PairingCode | null;
};
const EMPTY: CardState = { account: null, error: null, pairing: null };

/**
 * Signed-in servers with their campaigns, accounts and devices, and pairing
 * this install. Account requests go straight to each server.
 */
export default function ServerAccess({
  servers,
  localPlayerId,
  busy,
  onOpen,
  onServersChanged,
  notify,
}: {
  servers: KnownServer[];
  localPlayerId: string;
  busy: boolean;
  onOpen: (address: string, campaignId: string) => void;
  onServersChanged: () => Promise<void>;
  notify: (message: string) => void;
}) {
  const [cards, setCards] = useState<Record<string, CardState>>({});
  const [working, setWorking] = useState(false);
  const [now, setNow] = useState(nowSeconds);
  const update = (address: string, change: Partial<CardState>) =>
    setCards((all) => ({
      ...all,
      [address]: { ...(all[address] ?? EMPTY), ...change },
    }));
  const load = useCallback(async (address: string) => {
    try {
      const reply = await api.serverAccount(address, { type: "session" });
      if (reply.type === "account")
        update(address, { account: reply.account, error: null });
    } catch (e) {
      update(address, { error: errorOf(e) });
    }
  }, []);
  useEffect(() => {
    servers.forEach((s) => void load(s.address));
  }, [servers, load]);
  const counting = Object.values(cards).some(
    (c) => c.pairing && c.pairing.expiresAt > now,
  );
  useEffect(() => {
    if (!counting) return;
    const timer = setInterval(() => setNow(nowSeconds()), 1000);
    return () => clearInterval(timer);
  }, [counting]);
  const act = async (address: string, work: () => Promise<void>) => {
    setWorking(true);
    try {
      await work();
    } catch (e) {
      update(address, { error: errorOf(e) });
    } finally {
      setWorking(false);
    }
  };
  const accountReply =
    (address: string) =>
    async (request: Parameters<typeof api.serverAccount>[1]) => {
      const reply = await api.serverAccount(address, request);
      if (reply.type === "account")
        update(address, { account: reply.account, error: null });
    };
  const [pairError, setPairError] = useState<AppError | null>(null);
  const disabled = busy || working;
  return (
    <section className="server-access">
      <div className="section-head">
        <div>
          <h2>
            <Server size={20} /> My servers
          </h2>
          <p className="muted">
            Campaigns on servers this install is signed in to. Open one without
            an invitation.
          </p>
        </div>
      </div>
      {defaultServer && !servers.some((s) => s.address === defaultServer) && (
        <div className="panel" aria-label="Built-in server">
          <h3>{serverName(defaultServer)}</h3>
          <p className="muted">
            Not signed in on this computer yet. Join a campaign with its
            invitation token, or pair this device with a code from your other
            computer.
          </p>
        </div>
      )}
      {servers.length === 0 && !defaultServer && (
        <p className="muted">
          Not signed in to a server yet. Join with an invitation or pair this
          device.
        </p>
      )}
      {servers.map((server) => {
        const card = cards[server.address];
        const request = accountReply(server.address);
        return (
          <ServerCard
            key={server.address}
            server={server}
            account={card?.account ?? null}
            error={card?.error ?? null}
            pairing={card?.pairing ?? null}
            now={now}
            busy={disabled}
            localPlayerId={localPlayerId}
            onOpen={(campaignId) => onOpen(server.address, campaignId)}
            onRefresh={() => act(server.address, () => load(server.address))}
            onCreateCode={() =>
              act(server.address, async () => {
                const reply = await api.serverAccount(server.address, {
                  type: "create_pairing_code",
                });
                if (reply.type === "pairing_code") {
                  setNow(nowSeconds());
                  update(server.address, {
                    pairing: { code: reply.code, expiresAt: reply.expires_at },
                    error: null,
                  });
                }
              })
            }
            onRevoke={(deviceId) =>
              act(server.address, async () => {
                await request({ type: "revoke_device", device_id: deviceId });
                notify("Device signed out.");
              })
            }
            onRename={(name) =>
              act(server.address, async () => {
                await request({ type: "set_display_name", name });
                notify("Display name saved.");
              })
            }
            onForget={() =>
              act(server.address, async () => {
                await api.forgetServer(server.address);
                setCards(({ [server.address]: _, ...rest }) => rest);
                await onServersChanged();
              })
            }
          />
        );
      })}
      <PairDevice
        servers={servers}
        busy={disabled}
        onPair={(address, code, deviceName) => {
          setWorking(true);
          setPairError(null);
          api
            .serverAccount(address, {
              type: "redeem_pairing_code",
              code,
              device_name: deviceName,
            })
            .then(async (reply) => {
              if (reply.type === "paired") {
                update(address, { account: reply.account, error: null });
                await onServersChanged();
                notify("This device is paired.");
              }
            })
            .catch((e) => setPairError(errorOf(e)))
            .finally(() => setWorking(false));
        }}
      />
      {pairError && <p className="notice">{pairError.message}</p>}
    </section>
  );
}
