import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import ServerAddressField from "./ServerAddressField";
import { serverName } from "./server";

const builtIn = "wss://pokeverse.immortalis.com/room";

describe("server address", () => {
  it("shows the build's server by name, with another one on request", () => {
    const html = renderToStaticMarkup(
      <ServerAddressField
        value={builtIn}
        onChange={() => {}}
        builtIn={builtIn}
      />,
    );
    expect(html).toContain("<strong>pokeverse.immortalis.com</strong>");
    expect(html).toContain("Other server…");
    expect(html).not.toContain("<input");
  });

  it("asks for an address for another server or without a built-in one", () => {
    const other = renderToStaticMarkup(
      <ServerAddressField
        value="ws://127.0.0.1:39231/room"
        onChange={() => {}}
        builtIn={builtIn}
      />,
    );
    expect(other).toContain('value="ws://127.0.0.1:39231/room"');
    expect(other).toContain("Use pokeverse.immortalis.com");
    const none = renderToStaticMarkup(
      <ServerAddressField value="" onChange={() => {}} builtIn="" />,
    );
    expect(none).toContain("<input");
    expect(none).not.toContain("Use ");
  });

  it("names servers by their host", () => {
    expect(serverName(builtIn)).toBe("pokeverse.immortalis.com");
    expect(serverName("ws://192.168.1.5:39231/room")).toBe("192.168.1.5:39231");
  });
});
