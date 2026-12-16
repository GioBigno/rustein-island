# Result: GitHub Pages with the ship docs

## Changes
- `docs/index.html` (new): technical documentation of the ship, one static page, with a link to
  the ship source on `dev`.

## Validation
- Every fact on the landing page was checked against the code on `dev`.
- Page checked in headless Chrome at 1280 px and 400 px wide.
- The QR code in the printed PDF decodes (jsQR) to `https://giobigno.github.io/rustein-island/`.
- Not checked live: the site appears only after this reaches `main`.

## Questions and answers
- Q: GitHub Pages is now on for the project repo. A: it serves `main` `/docs`, which did not exist,
  so the site was a 404.
- Q: does the site have to be on `main`? A: no, but Giorgio decided to put it on `main`, which
  needs no settings change.
- Q: why not `feat/ship-basic`? A: it is merged and gets no new commits, so the docs would stay old.
- Q: "serve solo per domani". A: so the docs are a static snapshot, not rebuilt by a workflow.
- Q: "il sito deve essere serio, tipo
  https://cristiancazzanigaunitn.github.io/ciuc_planet_documentation/". A: the landing page is a
  technical documentation page; the parody dossier stays only in the printed PDF.
- Q: the groups are buyers, not rivals. A: the printed dossier was reworded for buyers.
- Q: static page only, or with the rustdoc too? A: Giorgio: GitHub Pages only on `main`, a serious
  page like the reference site. So one static page on `main`, no generated rustdoc.
- Q: two looks for the page, a sea theme and a declassified case file theme. A: the group chose the
  case file theme (manila folder, typewriter type, folder tabs, DECLASSIFIED stamp, wooden desk
  background). The technical content is the same.
