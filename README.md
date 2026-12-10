# Gramblit: CLI grammar checker

Development directed by Brian "Beej" Hall <beej@beej.us>; coded by
Claude. See `LICENSE.md` for indemnification details.

This README is for humans. The authoritative specification lives in
[docs/](docs/README.md); if this file and the docs disagree, the docs
win.

## Contents

* [Devcontainer](#devcontainer)

## Devcontainer

Includes Claude. VS Code should be able to figure it out.

Starting the container:

```
devcontainer up --workspace-folder .
```

Force image rebuild:

```
devcontainer up --remove-existing-container --workspace-folder . --build-no-cache
```

Running Claude:

```
devcontainer exec --workspace-folder . claude
```
