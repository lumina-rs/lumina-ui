# docs/

Every document lives in a folder that says what kind of document it is — the
same taxonomy as lumina's `docs/`. The root holds only this index; when adding
a doc, file it at creation:

| Folder | What lives here | Examples |
|---|---|---|
| `reference/` | Evergreen descriptions of **shipped** systems and standing guidance — written in present tense, amended as the system evolves | `THEME_SPECIFICATION.md`, `DESIGN_GUIDE.md`, `LAYOUT_PATTERNS.md` |
| `implementation_plans/` | Designs and plans for work **not yet done** (or still in progress), including the living roadmap | `IMPLEMENTATION_PLAN.md`, `UBUNTU_LAUNCHER_PLAN.md` |
| `completed/` | Plans whose work has fully landed — moved here verbatim from `implementation_plans/` as a record of what was decided and why | `NAVIGATION_PLAN.md`, `GLASS_WORKSHOP_PLAN.md` |
| `analyses/` | Point-in-time studies and audits — dated, not maintained | `GAP_ANALYSIS.md`, `TESTING_AUDIT.md` |

(`investigations/` — bug-diagnosis write-ups, as in lumina — appears when the
first one is written.)

Lifecycle rules:

- A plan starts in `implementation_plans/` and moves to `completed/` when the
  work has merged — move, don't rewrite; the plan is a historical record.
- If a completed feature deserves living documentation, that is a **new** doc
  in `reference/` describing the system as built, not the old plan.
- Analyses don't move; they are snapshots of when they were taken.
