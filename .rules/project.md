# Project conventions

## Project structure

- This is a Space Station 14 content repository using C# and RobustToolbox. Base guidance on the checked-in versions, existing patterns, and `.editorconfig`, not assumptions about other engines or upstream releases.
- `Content.Shared/`: shared client/server code. Account for networking, prediction, serialization, and authority boundaries when reviewing changes.
- `Content.Server/` and `Content.Client/`: server- and client-specific code. Respect these boundaries and existing namespaces.
- `Resources/`: game resources, including prototypes, localization, maps, and assets. Inspect relevant identifiers and references before recommending changes.
- `RobustToolbox/`: engine submodule. Treat engine and content ownership separately; do not recommend engine changes when an existing content-level pattern solves the problem.
- `Content.Tests/` and `Content.IntegrationTests/`: existing test coverage. Inspect relevant tests when investigating behavior; describe developer-run validation rather than running it yourself.

## Review guidance

- Read relevant systems, components, callers, events, and prototype definitions before recommending changes. Follow existing entity/component patterns and codebase conventions.
- Account for client/server behavior, lifecycle and cleanup, prototype inheritance, resource paths, and localization references where relevant.
- Follow `CONTRIBUTING.md` and the repository's licensing and attribution requirements. Do not remove metadata or assume an asset is available for unrestricted use.
- These conventions guide read-only analysis; they do not grant permission to modify code, resources, or assets.
