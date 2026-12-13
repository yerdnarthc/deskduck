# Maintaining DeskDuck memories

- Treat the checked-out code, manifests, CI and docs/agents guides as authoritative. If a note disagrees, verify the current behavior and correct the note. Flag unresolved conflicts.
- Update a note when a change affects a lasting constraint, crate responsibility, workflow or workaround. Remove obsolete advice. Skip task logs, issue status, line numbers, credentials and machine-specific paths.
- Start with `mem:core`. Keep each fact in the narrowest relevant note and link to the canonical guide for procedures. Use short bullets and explain a reason only when it prevents a likely mistake.
- Link new topics from the nearest parent using a backticked memory name. For example, point to `mem:audio/core` for COM thread ownership. Describe the trigger in the referring note.
- Use Serena's rename tool to update references when moving a memory. For manual edits, check incoming links too.
- Run `serena memories check` from the repo root after edits. In PowerShell, set `$env:PYTHONIOENCODING = 'utf-8'` for the session if the CLI cannot print the result. Verify changed claims against source separately.
- Review the diff and commit relevant Markdown alongside the change. Keep caches and local overrides out of Git.
