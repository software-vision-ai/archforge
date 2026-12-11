# ER diagrams

A person models a database: schemas, tables (entities) with columns, primary keys, and relationships
with their cardinalities, optionally creating the foreign key, and shows them on an ER diagram.
Manual: `docs/manual/04-er-model.md`.

Status: not yet driven end to end. The commands and parameters below are from
`archforge-cli describe`; prove each step and update this file the first time it runs.

## Sub-features

- ER-1: add a schema and an ER diagram of it.
- ER-2: add tables with columns; a column can join the primary key.
- ER-3: add a one-to-many relationship that creates its foreign key.
- ER-4: place the tables on the diagram and show the relationship.

## How to get to it (user POV)

- Diagrams explorer → **+** beside "ER diagrams".
- The Entity tool and the relationship tool's cardinality popover on an open ER diagram.
- Properties for columns and keys.
- Agents: the `er_*` MCP tools.

## Driving it with verify-archforge

Preconditions: a run with a project open.

- ER-1 to ER-4 as one batch (the diagram kind is `er`):
  ```json
  {"label": "verify: er", "steps": [
   {"command": "er.schema.add", "params": {"name": "shop"}},
   {"command": "diagram.add", "params": {"kind": "er", "element": "$0.id", "name": "Tables"}},
   {"command": "er.entity.add", "params": {"schema": "$0.id", "name": "customer"}},
   {"command": "er.attribute.add", "params": {"entity": "$2.id", "name": "id", "type": "integer", "primary_key": true}},
   {"command": "er.entity.add", "params": {"schema": "$0.id", "name": "orders"}},
   {"command": "er.attribute.add", "params": {"entity": "$4.id", "name": "id", "type": "integer", "primary_key": true}},
   {"command": "er.relationship.add", "params": {"from": "$2.id", "to": "$4.id", "from_end": "exactly-one", "to_end": "zero-or-more", "create_foreign_key": true}},
   {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$2.id", "x": 120, "y": 120}},
   {"command": "diagram.place", "params": {"diagram": "$1.id", "element": "$4.id", "x": 520, "y": 120}},
   {"command": "diagram.connect-all", "params": {"diagram": "$1.id"}}
  ]}
  ```
  Run it with `$V batch <file>`; read back with `$V exec er.entity.get '{...}'` (orders has a
  foreign-key column) and `diagram.get`; open the diagram by clicking and `$V shot er`.

## Gotchas

- Whether `diagram.add`'s `element` for an ER diagram is the schema is an assumption from the
  in-process acceptance test ("an ER diagram with its schema"); confirm on the first run.
- Saving an ER model that cannot become rows is refused, and the project stays open (the
  acceptance test `a_model_that_cannot_be_turned_into_rows_is_neither_saved_nor_closed_away`).
