# Plan: GitHub Pages with the ship docs

## Where
- `docs/` on `main`: GitHub Pages already serves `main` `/docs` ("Deploy from a branch").
- `docs/index.html`: hand-written technical documentation of the ship.

## Landing page
- Sections like the reference site: file structure, architecture, game loop, state model,
  decision logic, navigation, logging, tests, limits and roadmap. Facts taken from the code on
  `dev`. One static page only, like the reference site: no generated rustdoc.
- "Source on GitHub" points to `tree/dev/crates/ship`, because `main` has no ship code yet.

## Printed file
- The parody dossier is only in the printed PDF (not in the repo); its QR code points to
  `https://giobigno.github.io/rustein-island/`.
