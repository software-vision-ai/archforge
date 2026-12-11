# UML structure diagrams

A person models packages, classes and the relationships between them, and shows them on a UML
structure diagram: cards placed on the canvas, lines for the relationships, the diagram listed in the
Diagrams explorer and opened in a tab. Manual: `docs/manual/05-uml-class-model.md`.

## Sub-features

- SD-1: add a package and a UML structure diagram of it.
- SD-2: add classes to the package.
- SD-3: add an association between two classes.
- SD-4: place classes on the diagram and show their relationships.
- SD-5: open the diagram from the Diagrams explorer and see the cards and the line.

## How to get to it (user POV)

- Diagrams explorer (left rail, first icon) → **+** beside "UML structure diagrams", or the tab
  strip's **+** → New diagram → UML structure diagram.
- The canvas tools at the bottom (classifier tool, relationship tool) on an open diagram.
- Models explorer → **+** for a package.
- Agents: the `uml_*` and `diagram_*` MCP tools, which run the same commands.

## Driving it with verify-archforge

Preconditions: a run with a project open (README, baseline). Write the batch to the run's evidence
folder so the steps are part of the proof.

- Build the model and the diagram as one undo step (SD-1 to SD-4):
  ```sh
  R=$(readlink plan/verify/latest)
  cat > "$R/evidence/shop-batch.json" <<'EOF'
  {"label": "verify: shop", "steps": [
   {"command": "uml.package.add", "params": {"name": "Shop"}},
   {"command": "diagram.add", "params": {"kind": "uml.structure", "element": "$0.id", "name": "Domain"}},
   {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Order"}},
   {"command": "uml.class.add", "params": {"package": "$0.id", "name": "Customer"}},
   {"command": "uml.association.add", "params": {"from": "$3.id", "to": "$2.id", "name": "places"}},
   {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$2.id", "x": 120, "y": 120}},
   {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$3.id", "x": 520, "y": 120}},
   {"command": "diagram.connect-all", "params": {"diagram": "$1.id"}}
  ]}
  EOF
  $V batch "$R/evidence/shop-batch.json" > "$R/evidence/01-batch-result.json"
  ```
  Result: `"undo": "verify: shop"` and 8 results; `results[0].id` is the package,
  `results[1].id` the diagram, `results[7]` is `{"added": 1}`.
- Read the classes back (SD-2): `$V exec uml.class.list '{"package":"<package id>"}'` lists
  `Order` and `Customer`.
- Read the diagram back (SD-4): `$V exec diagram.get '{"diagram":"<diagram id>"}'` has 2 nodes at
  (120, 120) and (520, 120) and 1 edge whose `element` is the association.
- Open it in the window (SD-5): `$V where workspace.explorers.diagrams <w>` → `app_click`; in a
  fresh `app_screenshot` double-click the diagram's row under "UML structure diagrams". Then
  `$V app document.inspect` shows the diagram id in `tabs` and `diagram`, and `$V shot
  diagram-open` shows both cards joined by a line.

## Gotchas

- `view.open-diagram` through the control channel answers OK but opens no tab: open diagrams by
  clicking (SKILL.md, Gotchas).
- `diagram.connect` needs `source` and `target` nodes; `diagram.connect-all` is the simple way to
  draw every relationship between the placed elements.
- An association's name is not drawn on the line by default; check it with a read, not the picture.
- `uml.class.list` needs `package`.
