# Wiki — agent guidance

Operational rules for agents editing this directory. The human-facing
conventions are in [README.md](README.md); project-wide rules (in particular
"anything the user sees is documented in exactly one place") are in the root
[AGENTS.md](../AGENTS.md). This file does not restate either.

## Where things go

| Path | Role |
| --- | --- |
| `pages/` | One dated page per session that produced knowledge worth keeping. |
| `INDEX.md` | Catalogue of `pages/`: newest first, plus topic clusters. |
| `QUESTIONS.md` | Settled questions, so they are not re-litigated. Check it before deciding anything it already answers. |
| `TEMPLATE.md` | Page skeleton: Context, What changed, Decisions, Follow-ups, optional Verification. |
| `docs/` | User documentation. `MORE.md` owns shortcuts, the state format and supported formats; `INSTALL.md` owns install, first run and uninstall. |
| `images/` | Screenshots referenced by pages. |

## Creating a page

- Name it `YYYY-MM-DD-short-slug.md` — date and topic only, no ticket prefix
  in the filename. Start from [TEMPLATE.md](TEMPLATE.md).
- `Ticket:` is the ticket ID, or `none (<how the work was asked for>)` for
  session asks. Older pages keep their ticket-prefixed titles; do not rename
  a page or its title without updating every `INDEX.md` entry for it too.
- Link to source files and commits rather than pasting code. Record test
  counts and verification as dated snapshots, not live claims.
- Add the page to [INDEX.md](INDEX.md): first in `## Pages` (newest first,
  summary plus date, link text matching the page's `#` title) and under a
  topic cluster when one fits: Playlist; Sliders, theme and backdrop;
  Player foundation.

## Editing existing pages

- Pages are dated session records. When later work supersedes a claim, keep
  the original text and add a dated note — `Update (YYYY-MM-DD): …` — that
  points at the newer page, and have the newer page link back. Fix in place
  only plain errors: a wrong file, section, value, or shortcut.
- One change gets one canonical page. If a later session touches the same
  code again (for example a palette field), link the earlier page instead of
  recounting the change. Do not add a second, generated copy of a page that
  already exists in hand-written form.
- When a `QUESTIONS.md` answer is superseded, update the answer itself and
  link the page that superseded it; do not leave both versions standing.
- `docs/` claims must be checked against the code before writing: bindings
  in `src/actions.rs`, menus in `src/main.rs`, schemas and defaults in
  `src/settings/`, palette values in `src/ui/theme.rs`. Shortcut changes
  land in `MORE.md`'s table in the same change as the code.

## Before finishing

- Every relative link resolves, and every file in `pages/` is in `INDEX.md`.
  This catches the drift this file exists to prevent:

  ```console
  $ python3 - <<'PY'
  import re, pathlib
  for p in pathlib.Path('wiki').rglob('*.md'):
      for url in re.findall(r'\]\(([^)]+)\)', p.read_text()):
          if not url.startswith(('http', '#')) and not (p.parent / url.split('#')[0]).exists():
              print('broken:', p, url)
  idx = pathlib.Path('wiki/INDEX.md').read_text()
  print('unindexed:', [p.name for p in pathlib.Path('wiki/pages').glob('*.md')
                        if p.name not in idx])
  PY
  ```

- No stray files (lock files, scratch exports) are left in `wiki/`.
- Markdown only — no build step. Keep the existing wrapped-line style.
