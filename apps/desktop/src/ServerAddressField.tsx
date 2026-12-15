import { useState } from "react";
import { defaultServer, serverName } from "./server";

/** The server to use: the build's own server, shown by name, or another
 * typed under "Other server…" (for local testing, say). With no built-in
 * server it is a plain address field. */
export default function ServerAddressField({
  value,
  onChange,
  builtIn = defaultServer,
}: {
  value: string;
  onChange: (address: string) => void;
  builtIn?: string;
}) {
  const [other, setOther] = useState(!builtIn || value !== builtIn);
  if (builtIn && !other)
    return (
      <div className="inline between server-address">
        <span>
          Server <strong>{serverName(builtIn)}</strong>
        </span>
        <button
          type="button"
          className="link"
          onClick={() => {
            setOther(true);
            onChange("");
          }}
        >
          Other server…
        </button>
      </div>
    );
  return (
    <label>
      Server address
      <input
        placeholder="wss://your-server.example/room"
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
      {builtIn && (
        <button
          type="button"
          className="link"
          onClick={() => {
            setOther(false);
            onChange(builtIn);
          }}
        >
          Use {serverName(builtIn)}
        </button>
      )}
    </label>
  );
}
