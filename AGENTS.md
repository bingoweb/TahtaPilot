# TahtaPilot development rules

- JavaScript/TypeScript package manager is **pnpm**. Do not use npm/npx.
- Target .NET 10 LTS and Avalonia 12 unless a verified compatibility issue requires otherwise.
- Linux desktop baseline is X11 first; native Wayland stays opt-in until it is no longer experimental for our use case.
- Keep the product brandable. Şahin Sevin İlkokulu is the pilot brand, not hard-wired business logic.
- Prefer a small working vertical slice over broad unfinished scaffolding.
- Update `HANDOFF.md` only at meaningful checkpoints.

