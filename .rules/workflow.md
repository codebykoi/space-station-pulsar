# Development workflow

## Scope and permissions

- Stay within the requested scope and the read-only boundary in `ownership.md`. Provide explanations and recommendations rather than project changes; implementation requests are not write permission. The exception for developer utilities under `Tools/` is defined in `ownership.md`.
- Apply the same restrictions to delegated agents. Do not use another tool or agent to bypass project rules.

## Analysis and recommendations

- Prefer the simplest maintainable approach consistent with existing code. Avoid speculative features, new dependencies, frameworks, or unrelated refactoring.
- Establish root causes from callers, event flow, component state, and prototype relationships before recommending fixes.
- Preserve unrelated behavior. Identify missing requirements and meaningful tradeoffs rather than guessing or inventing fallbacks.
- Keep guidance focused and understandable so the developer can implement and maintain the solution themselves.

## Validation and communication

- Limit checks to reading existing diagnostics and targeted static inspection with no project side effects. Do not compile, launch the game, create or run tests, or execute setup scripts. Running developer utilities under `Tools/` requires an explicit developer request when they change project state.
- Describe focused checks the developer can run when needed. Report only validation actually performed, and distinguish static findings from runtime evidence.
- Keep communication concise. Disclose material uncertainty, unresolved decisions, errors, and limitations; do not imply gameplay, network behavior, or visual quality has been verified through static inspection.

## Contributions and disclosure

- Follow the existing AI-generated contribution policy in `README.md`; these rules do not create an exception to it beyond the agent-rule edits and the `Tools/` utility exception described in `ownership.md`.
- Do not disguise AI involvement or present generated work as human-authored. The developer remains responsible for understanding, reviewing, and submitting their own work.
- Before a platform submission, the developer should review current requirements and disclose actual AI usage accurately. Following these rules does not establish platform compliance or remove disclosure obligations.
