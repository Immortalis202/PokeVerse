import { describe, expect, it } from "vitest";
import { errorOf } from "./api";

describe("error messages", () => {
  it("retains non-enumerable Error and subclass messages", () => {
    expect(errorOf(new Error("The item is no longer in the bag."))).toEqual({
      code: "error",
      conflicts: [],
      message: "The item is no longer in the bag.",
    });
    expect(errorOf(new TypeError("Network request failed")).message).toBe(
      "Network request failed",
    );
  });
  it("preserves protocol codes and conflicts for stale-save and pending-command recovery", () => {
    const error = {
      code: "disconnected",
      message: "Retry the original action",
      conflicts: ["sheet"],
      detail: "retained",
    };
    expect(errorOf(error)).toEqual(error);
  });
  it("gives strings and other thrown values readable messages", () => {
    expect(errorOf("Rejected").message).toBe("Rejected");
    expect(errorOf(null).message).toBe("null");
    expect(errorOf({ message: 42 }).message).toBe("42");
  });
});
