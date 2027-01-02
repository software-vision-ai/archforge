# Agent access over MCP

An agent drives the open project through `archforge-cli mcp --bridge <port>`: it lists Archforge's
tools, reads the document and runs commands, and the window shows each change with undo covering it.
Manual: `docs/manual/07-agents.md`.

## Sub-features

- AA-1: the bridge answers `initialize` as server `archforge`.
- AA-2: `tools/list` offers the fixed tools and one tool per command.
- AA-3: a read tool (`inspect_document`) reports the open project.
- AA-4: a change tool runs a command that the window shows and undo reverses.
- AA-5: `--read-only` offers only reading tools and refuses the rest.
- AA-6: the diagram tools carry a structure diagram's type: `diagram_add` takes `type`,
  `diagram_set_type` changes it, and `diagram_list` and `diagram_get` give it back.
- AA-7: the object tools make, name, classify, move, list and remove objects in a package:
  `uml_object_add`, `uml_object_rename`, `uml_object_move`, `uml_object_set`, `uml_object_list`,
  `uml_object_instances` listing a classifier's instances, and `element_remove` taking an object
  with its slots, the links at it and the values that name it. `uml_object_set` also gives an object
  its own value, `specification`, which `uml_object_list` gives back (OD-25 of
  [object-diagrams.md](object-diagrams.md)). The link tools join objects along
  an association: `uml_link_add`, `uml_link_reconnect` and `uml_link_list`, with `element_remove`
  taking a link with its slots.
- AA-8: the slot tools give an object its values: `uml_slot_set` sets one attribute its classifiers
  have or inherit, `uml_slot_clear` leaves it out again and `uml_slot_list` lists every attribute
  it may have a value for, with its values. `uml_slot_show_type` has a diagram show a value's type
  (OD-12 of [object-diagrams.md](object-diagrams.md)), and `uml_slot_show_path` draw a value that
  names an object as a path to it (OD-27 there). `uml_object_findings` lists what objects and
  links have provably wrong against their classes (OD-23 there).
- AA-9: the actor tools make, rename, move and list actors in a package: `uml_actor_add`,
  `uml_actor_rename`, `uml_actor_move` and `uml_actor_list`, with `element_describe` describing one and
  `element_remove` taking it (UC-19 and UC-20 of [use-case-diagrams.md](use-case-diagrams.md)).
- AA-10: the use case tools make, rename, move and list use cases in the element that owns each, say who could own
  one and set their subjects: `uml_use_case_add`, `uml_use_case_rename`, `uml_use_case_move`,
  `uml_use_case_list`, `uml_use_case_owners`, `uml_use_case_subject_add` and `uml_use_case_subject_remove` (UC-25
  to UC-27 there). A subject stays while a diagram draws the use case inside its boundary (UC-38 there).
- AA-11: the component tools make, rename, move and list components in a package: `uml_component_add`,
  `uml_component_rename`, `uml_component_move` and `uml_component_list` (UC-30 there).
- AA-12: an actor and a use case are associated with `uml_association_add`, and either end is moved with
  `uml_relationship_reconnect`; what UML rules out and what Archforge does not make are refused, each with its own
  reason, and no edit gives two associated use cases a subject in common (UC-31 there).
- AA-13: a use case includes another with `uml_include_add`, either end or both are moved with `uml_relationship_reconnect`,
  and what would close a circle, or include a use case a second time, is refused by the names of the use cases (UC-34
  there). `diagram_connect` and `diagram_connect_all` draw it on a use case diagram (UC-36 there).

## How to get to it (user POV)

- Start Archforge with `--control <port>`, then point the agent's MCP configuration at
  `archforge-cli mcp --bridge <port>` (this repository's `.mcp.json` does so for port 47000).
- In the app, Chat gives a conversation its own access (`--token-file`), which this file does not
  cover.

## Driving it with verify-archforge

Preconditions: a run with a project open.

- AA-1 to AA-3, as one exchange recorded to evidence:
  ```sh
  printf '%s\n' \
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"verify","version":"0"}}}' \
    '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
    '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
    '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"inspect_document","arguments":{}}}' \
    | $V mcp > "$R/evidence/mcp.jsonl"
  ```
  Result: id 1 has `serverInfo.name` `archforge`; id 2 lists the tools (226 on 2026-12-15, before `uml_slot_show_type` and `uml_slot_show_path` made two more, the six
  object tools and the three link tools of AA-7 and the three slot tools of AA-8 among them); id 3's
  `content[0].text` is JSON whose `project.name` is the open project's.
- AA-6, diagram types, from the same `mcp.jsonl`: `diagram_add`'s `inputSchema` has an optional
  string `type` (default empty), `diagram_set_type` requires `diagram` and `type`, and id 1's
  `instructions` name `diagram_set_type`. With a project open, `diagram_list` and `diagram_get`
  answer a `type` for every diagram (structure-diagrams.md, SD-6).
- AA-7, objects, through `$V exec` with a project open: `uml.package.add {"name": "Sales"}`, two
  `uml.class.add` in it, Person (an attribute `age`) and Order, then
  `uml.object.add {"package": <Sales>, "name": "don", "classifiers": [<Person>]}` and
  `uml.object.add {"package": <Sales>}` (anonymous). Result: `uml.object.list {"package": <Sales>}`
  gives both in that order, don with `classifiers` `[{id, name: "Person"}]`, the other with name
  `""`; a third `uml.object.add` named `DON` is refused "there is an object named don already",
  while one named `Person` is made. `uml.object.rename` don to `Don`, `uml.object.set` its
  `classifiers` to `[<Order>, <Person>]`, and `uml.object.move` it into a new package each answer
  its id, each one undo step (`$V app document.inspect`). `uml.object.set` with a stereotype's id
  in `classifiers` is refused, saying the stereotype classifies no object.
  `uml.object.instances {"classifier": <Person>}` gives the objects Person classifies, by package,
  each with `id`, `name`, `header` (`Don : Order, Person` after the set above) and `package`
  `{id, name}`; once don is set to `[<Order>]` alone, Person's list leaves him out and Order's has
  him. Given a package's id it is refused, saying the package classifies no object. Finally
  `element.remove {"ids": [<don>]}`
  takes it with its slots, and undo brings it back. The same calls as tools through `$V mcp`
  (`uml_object_add` and the rest) answer alike. Driven 2026-12-14 on main ed150900, with Family in
  place of Sales and Person, Employee and Dog in place of Person and Order; `uml.object.set` is the
  undo step `Set object`.
- AA-9, actors, through `$V exec` with a project open: in a package Library with a package Desk in it,
  `uml.actor.add {"package": <Library>, "name": "Member"}` answers its id, one undo step `Add actor`. Add
  `Clerk` to Desk in the same way: `uml.actor.list {"package": <Library>}` gives Member alone, with its
  `id`, `name`, `description`, `package` and `path`, `["<project>", "Library"]`, and without a package
  Clerk too. A second `member` in Library is refused "there is an actor named Member already", a name of
  spaces "the name is empty", and a call without a package says that `package` is required. With a class,
  an object and a stereotype in the project, Member as an attribute's `type`, the object's classifier, an
  end of `uml.association.add` or the `element` of `uml.stereotype.apply` is refused, saying it is an
  actor. `element.describe {"element": <Member>, "text": "Borrows books."}` and `uml.actor.move {"actor":
  <Member>, "package": <Desk>}` keep its id, and `uml.actor.list` gives the description and the new path;
  the move is one undo step `Move actor`. A move to a package that has a `member` is refused with its name,
  and one with a class or a profile as `package` says that it is not a package. The same calls as tools
  through `$V mcp` answer alike. Last, in a new project without a package,
  `uml.actor.add {"name": "Member"}` says "There is no package yet", and the tool `uml_actor_add` that
  the argument `package` is missing; with `"package": ""` both say "There is no package yet".
  `uml.package.list` stays empty, and so do `uml.actor.list`, `uml.link.list`,
  `uml.generalization-set.list` and `uml.object.findings` with `{}`. With an id that no package has,
  `uml.actor.list` is refused.
- AA-10, use cases, through `$V exec` with a project open: in a package Library with a class Desk and an actor Member,
  `uml.use-case.add {"owner": <Library>, "name": "Lend"}` answers its id, one undo step `Add use case`. Add `Scan` to
  Lend. `uml.use-case.list {"owner": <Lend>}` gives Scan alone, with its `owner`, and `path`
  `["<project>", "Library", "Lend"]`. Refused, changing nothing: a second `lend` in Library, "Library has a use case
  named Lend already"; a name of spaces; no `owner`; a diagram or a built-in type as the owner; Lend moved into Scan,
  "Scan lies inside Lend"; Member as a subject, "is an actor, which offers no use cases"; Lend as an attribute's
  `type`. `uml.use-case.owners {"use_case": <Lend>}` lists Library as `current` and Desk and Member as `allowed`.
  `uml.use-case.subject.add` with Desk, then `uml.use-case.move` to Desk: Scan, the subject and the ids stay.
  `element.remove {"ids": [<Desk>]}` takes both along, and undo brings them back. `diagram.place` of Lend on a
  `uml.use-case` diagram answers a node, which `diagram.get` gives with `title` "Lend", 240 wide and 92 high; a second
  time it is refused, and on a `uml.structure` diagram too, "a uml.structure diagram does not show a use case". Place Desk
  around it on that diagram: Lend has no subject still. Add Desk, and `uml.use-case.subject.remove` is refused, naming the
  diagram and the node; in a batch after `diagram.move` of that node out of the boundary it passes. With `--read-only`, `tools/list` has
  `uml_use_case_list` and `uml_use_case_owners` and none of the others.
- AA-11, components, through `$V exec` with a project open: in a package Library with a class Desk and a use case Lend,
  `uml.component.add {"package": <Library>, "name": "Kiosk"}` answers its id, one undo step `Add component`.
  `uml.use-case.add {"owner": <Kiosk>, "name": "Scan"}` and `uml.use-case.subject.add` with Lend and Kiosk:
  `uml.component.list {"package": <Library>}` gives Kiosk with `owned_use_cases` Scan, `offered_use_cases` Lend and
  `path` `["<project>", "Library"]`. Refused, changing nothing: a second `desk`, as Library has a class of the name; no
  `package`; a class as the package; Kiosk as an attribute's `type`, an object's classifier, an end of
  `uml.association.add`, the owner of `uml.nested.add` and the `element` of `uml.stereotype.apply`, each saying it is a
  component; `diagram.place` of it on a `uml.use-case` and on a `uml.structure` diagram. `uml.component.move` to
  another package keeps its id, its use cases and its diagrams. `element.remove` takes Scan along and leaves Lend
  without a subject, and undo brings all back. With `--read-only`, `tools/list` has `uml_component_list` and none of
  the others.
- AA-12, an actor and a use case associated, through `$V exec` with a project open: in a package Library with the actors
  Member and Clerk, the use cases Lend and Scan and a class Desk, `uml.association.add {"from": <Lend>, "to": <Member>}`
  answers its id, one undo step `Add association`. `uml.relationship.list {"class": <Member>}` gives it with `from`
  Member and `to` Lend, and with Lend's id the same. Refused, changing nothing: the same pair again from either side,
  "are associated already"; `kind` `directed`; `uml.association.set-end` with `navigable` true; Member with Clerk, "UML
  associates an actor only with"; Member with Desk, Lend with Scan, and Member or Lend with a
  component Kiosk from either side, "UML allows". `uml.relationship.reconnect` with
  `end` `source` moves it to Clerk and keeps its id; `class` Desk is refused. With `class` Member and `other` Scan it
  moves both ends in one undo step. `element.remove {"ids": [<Clerk>]}`
  takes it along, and undo brings it back. In the project `kept` of the prepared files, with Renew and Return
  associated, `uml.use-case.subject.add` of a subject that the other has is refused, naming both use cases and the
  subject.
- AA-13, includes, through `$V exec` with a project open: in a package Library with the use cases Reserve, Renew, Check and
  Find and an actor Member, `uml.include.add {"including": <Reserve>, "included": <Check>}` answers its id, one undo step
  `Add include`, and Renew includes Check in the same way. `uml.relationship.list` with `class` Check gives both, each with
  `including` and `included` and without `from` and `to`; `uml.use-case.list` gives Reserve `includes` `[{id, name: "Check",
  include}]`. Let Check include Find. Refused, changing nothing: Reserve and Check again, "Reserve includes Check already";
  Reserve with itself, "a use case cannot include itself"; `{"including": <Find>, "included": <Reserve>}`, "Reserve already
  includes Find through Check. A use case cannot include itself, even through another use case."; Member at either end, "is an actor".
  `uml.relationship.reconnect {"relationship": <the first>, "end": "source", "class": <Renew>, "other": <Find>}` moves both
  ends in one undo step, and the include keeps its id. `element.describe` describes it. `element.remove {"ids": [<Check>]}` takes along
  every include at it, and undo brings them back. Merge two branches that each add one half of a circle
  ([merged-branches.md](merged-branches.md) has the way): the project opens with both, `uml.use-case.rename` and an include
  between two others work, and removing one of the two includes repairs it.
- AA-7, links, through `$V exec` with a project open: in a package Family, a class Person, an
  association `uml.association.add {"from": <Person>, "to": <Person>, "name": "parenthood"}` with
  its ends' roles set to `father` and `son` (`uml.association.set-end`), and the objects don and
  jim of Person. `uml.link.add {"association": <parenthood>, "ends": [<don>, <jim>]}` answers the
  link's id, one undo step; `uml.link.list {"object": <don>}` gives it with `association`
  `{id, name: "parenthood"}` and `ends` `[{end: {name: "father"}, object: {name: "don"}},
  {end: {name: "son"}, object: {name: "jim"}}]`, and `uml.object.list` still gives two objects.
  `uml.link.add` with one object is refused, saying a link of parenthood has an object at each of
  its 2 ends; with a class's id at an end, saying it is a class, not an object.
  `uml.link.reconnect {"link": <link>, "end": 1, "object": <don>}` makes a link from don to
  himself. `element.remove {"ids": [<parenthood>]}` is refused, saying parenthood classifies 1
  link; `element.remove {"ids": [<don>]}` takes the link with him, and undo brings both back. In
  the window, deleting don lists "1 link goes with it." The same calls as tools through `$V mcp`
  (`uml_link_add` and the rest) answer alike. Driven 2026-12-14 on main ed150900, with a 3-ary link
  `walk` beside it; the delete dialog was not, as Delete reaches no background window (Gotchas).
- AA-8, through `$V exec` with a project open: in a package Family, a class Person with
  `uml.attribute.add` for `name` of String, `age` of Integer (its `type` must be given) and `tags` of
  String with `"multiplicity": "0..3"`, a class Employee specializing Person (`uml.generalization.add`) with a
  private `salary`, and an object don of Employee.
  - `uml.slot.list {"object": <don>}` gives `features` in the order salary, name, age, tags, each
    with `values` null and `slots` 0; `name` says `classifier` `{id, name: "Person"}` and
    `inherited` true, `salary` `inherited` false.
  - `uml.slot.set {"object": <don>, "feature": "age", "values": ["42"]}` answers `{id, slot,
    values: ["42"]}`, the undo step `Set slot`, and Models shows `age = 42` under don's row. Set to
    `["43"]`, it answers the same `slot`. `uml.slot.set` of `name` to `[null]` lists `values`
    `[null]` and shows `name = null`; to `["null"]` it lists `["null"]` and shows `name = "null"`.
  - Refused, changing nothing: `values` `[]`, saying to give one or clear; `["old"]` for `age`,
    which takes a whole number; `["a", null]` for `tags`; four tags; `feature` `colour`, saying no
    classifier of the object don has it.
  - `element.remove {"ids": [<age>]}` is refused, saying age is set on the object don and to clear
    it first. `uml.slot.clear {"object": <don>, "feature": "age"}` answers don's id, `Clear slot`,
    and the same removal goes through; `uml.slot.clear` again is refused, as there is nothing to clear.
  - The same calls as tools through `$V mcp` (`uml_slot_set` and the rest) answer alike. Driven
    2026-12-15 on afbf9a07: after a save, changing `age` shows one change in Versions, named
    `don : Employee / age = 44`, and every value is the same, in order, after a close and a reopen.
    The removal of `age` once cleared was not driven.
  - A value that names an object is OD-13 of [object-diagrams.md](object-diagrams.md).
- AA-4: call a change tool such as `uml_package_add` with `{"name": "Billing"}`, then check with
  `$V exec uml.package.list '{}'` and `$V app document.inspect` (a new undo step). Not yet driven.
- AA-5: the same exchange through `cli mcp --bridge <port> --read-only` must list no change tools
  and refuse a call of one. The helper's `mcp` verb takes no flags yet: run
  `HOME="$R/home" "$R/Archforge Verify.app/Contents/MacOS/archforge-cli" mcp --bridge <port> --read-only`.
  Not yet driven.

## Gotchas

- The session's own `mcp__archforge__*` tools talk to the person's instance on 47000. Never use them
  to verify a run.
- The bridge needs the run's HOME to find the control token; `$V mcp` sets it.
- One JSON-RPC message per line; stdin closing ends the server.
- A `tools/call` answers the command's whole reply as text: `content[0].text` parses to
  `{"result": ..., "undo": ...}`, so read `.result.links`, not `.links`.
