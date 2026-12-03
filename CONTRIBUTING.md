# Contributing to `rusjak`

Thanks for contributing! Keep the codebase clean, modular, and zero-warning.

## Workflow

1. Branch off `main` (`feat/<topic>` or `fix/<topic>`).
2. Add or update SQL migrations in `migrations/` (never modify already-applied migrations).
3. If scaffolding a new domain module, use:
   ```bash
   make new-module NAME=your_module
   ```
4. Before opening a PR, ensure all checks pass:
   ```bash
   make fmt
   make lint
   make test
   ```
