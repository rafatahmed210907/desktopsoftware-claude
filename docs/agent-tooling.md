# Agent tooling

Notes for setting up OpenCode with frontend / desktop-app skills on this repo.

## What is already in the repo

- `AGENTS.md` - project instructions (commands, layout, design system, safety
  rules) that agents read automatically.
- `docs/development.md` - build and debug workflow.
- `.github/RELEASE_NOTES_TEMPLATE.md` - release notes skeleton.

## Recommended OpenCode plugins and skills

OpenCode reads plugins from `opencode.json` (`"plugin": [...]`) or a global
config, and skills from the skills directory of your install. Useful ones for
this project:

| Tool | Why |
|---|---|
| `frontend-design` skill | Keeps new components inside the design system (tokens, glass panels, myths-inspired spacing). |
| `webapp-testing` / browser plugin | Drives the Vite dev server (`npm run dev`) to verify UI changes visually. |
| TypeScript / ESLint language servers | Inline diagnostics for `frontend/`. |
| rust-analyzer | Inline diagnostics for the workspace crates. |

## Plugins for desktop app development

- Keep Tauri v2 and React 19 documentation at hand (`docs/` links).
- A browser/devtools plugin is useful in dev, but devtools are disabled in the
  shipped exe (`devtools: false`, no right-click menu).
- For visual review, run the frontend standalone with
  `npm --prefix frontend run dev` and open `http://localhost:5173` in a browser
  (the bridge commands fall back to mocks with `?mockBridge=1`).

## Adding more

Install extra plugins with:

```
npm install -D <plugin-package>
```

and list them in `opencode.json`, then restart the agent. Skills are plain
markdown files placed in the skills directory; keep project-specific ones in
this repo so they travel with the code.
