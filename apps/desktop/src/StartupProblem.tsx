import type { AppError } from "./bindings/AppError";

/** What to do about a database the app refused to open. */
export function startupAdvice(problem: AppError): string {
  if (problem.code !== "migration")
    return "Close PokeVerse, check its installation, then start it again.";
  if (problem.message.includes("library.db"))
    return "Close PokeVerse, delete that file and start it again. This computer then signs out of its servers and loses its saved campaign copies and the GM's private encounter drafts; campaigns and characters stay on the servers.";
  return "Close PokeVerse, delete that file and start it again. Campaigns and characters stay on the servers.";
}

/** Shown instead of the workspace when the app cannot open its catalog
 * or databases, so the reason is visible: without it the window would
 * never open. */
export default function StartupProblem({ problem }: { problem: AppError }) {
  return (
    <div className="loading" role="alert">
      <div className="brand-mark">P</div>
      <h2>PokeVerse cannot open its data</h2>
      <p className="startup-problem">{problem.message}</p>
      <p className="startup-problem muted">{startupAdvice(problem)}</p>
    </div>
  );
}
