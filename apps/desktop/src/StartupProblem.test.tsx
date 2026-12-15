import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import StartupProblem, { startupAdvice } from "./StartupProblem";

const problem = (code: string, message: string) => ({
  code,
  message,
  conflicts: [],
});

describe("startup problems", () => {
  it("show the refusal and which file to delete", () => {
    const refused = problem(
      "migration",
      "/home/p/.local/share/com.pokeverse.desktop/library.db was written by an earlier development build of PokeVerse; delete it to start fresh",
    );
    const html = renderToStaticMarkup(<StartupProblem problem={refused} />);
    expect(html).toContain("PokeVerse cannot open its data");
    expect(html).toContain("com.pokeverse.desktop/library.db was written");
    expect(html).toContain('role="alert"');
    expect(startupAdvice(refused)).toContain("signs out of its servers");
  });

  it("say what is kept for other databases and other problems", () => {
    expect(
      startupAdvice(
        problem(
          "migration",
          "/data/campaigns.db needs a newer PokeVerse version",
        ),
      ),
    ).toContain("stay on the servers");
    expect(
      startupAdvice(problem("storage", "unable to open catalog")),
    ).toContain("check its installation");
  });
});
