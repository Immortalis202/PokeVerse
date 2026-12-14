import { useRef, useState } from "react";
import { Wallet } from "lucide-react";
import { errorOf } from "./api";
import type { Sheet } from "./bindings/Sheet";
import { useCharacterSession } from "./characterSession";

export default function TrainerWallet({ trainer }: { trainer: Sheet }) {
  const { campaign, send, pending } = useCharacterSession();
  const dialog = useRef<HTMLDialogElement>(null);
  const [revision, setRevision] = useState(0);
  const [balance, setBalance] = useState("");
  const [reason, setReason] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const entries = campaign?.wallets?.[trainer.id] ?? [];
  const current = entries.at(-1);
  const stale = revision !== (current?.revision ?? 0);
  const disabled = !send || pending || saving || stale || trainer.archived;
  const label = current
    ? "Money " + current.balance.toLocaleString()
    : "Balance not recorded";
  if (!campaign)
    return (
      <span className="profile-money">
        <Wallet size={15} />
        {label}
      </span>
    );
  return (
    <>
      <button
        className="profile-money"
        onClick={() => {
          setBalance(current ? String(current.balance) : "");
          setRevision(current?.revision ?? 0);
          setReason("");
          setError("");
          dialog.current?.showModal();
        }}
      >
        <Wallet size={15} />
        {label}
      </button>
      <dialog
        className="trainer-wallet"
        ref={dialog}
        aria-label="Trainer wallet"
      >
        <div className="section-head">
          <h2>{trainer.name} · Wallet</h2>
          <button onClick={() => dialog.current?.close()}>Close</button>
        </div>
        <p>{label} · Visible only to the owner and GM.</p>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!send || disabled || !reason.trim() || !balance) return;
            setSaving(true);
            setError("");
            try {
              await send({
                type: "set_balance",
                trainer_id: trainer.id,
                balance: Number(balance),
                previous_revision: revision,
                reason: reason.trim(),
              });
              dialog.current?.close();
            } catch (err) {
              setError(errorOf(err).message);
            } finally {
              setSaving(false);
            }
          }}
        >
          <label>
            New balance
            <input
              type="number"
              min="0"
              max="999999999"
              step="1"
              required
              disabled={disabled}
              value={balance}
              onChange={(e) => setBalance(e.target.value)}
            />
          </label>
          <label>
            Reason
            <input
              required
              maxLength={240}
              disabled={disabled}
              value={reason}
              onChange={(e) => setReason(e.target.value)}
            />
          </label>
          <button className="primary" disabled={disabled || !reason.trim()}>
            {saving ? "Saving…" : "Save balance"}
          </button>
        </form>
        {stale && !saving && (
          <p role="alert">Balance changed. Reopen this wallet to review it.</p>
        )}
        {error && <p role="alert">{error}</p>}
        <h3>Transactions · newest first</h3>
        {[...entries].reverse().map((entry, i) => {
          const prev = entries[entries.length - 2 - i];
          const change = entry.balance - (prev?.balance ?? 0);
          return (
            <div key={entry.revision} className="list-row">
              <div>
                <strong>{entry.reason}</strong>
                <p>
                  {entry.actor === trainer.owner_id ? "Owner" : "GM"} ·{" "}
                  {entry.actor}
                </p>
              </div>
              <div>
                {prev ? (change >= 0 ? "+" : "") + change : "Opening"} →{" "}
                {entry.balance}
              </div>
            </div>
          );
        })}
      </dialog>
    </>
  );
}
