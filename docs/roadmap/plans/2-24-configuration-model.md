# Plan 2.24: Configuration model

Roadmap item [2.24](../phase-2-object-model.md#2-24) (XL, needs [2.3](../phase-2-object-model.md#2-3),
[2.7](../phase-2-object-model.md#2-7) and [2.49](../phase-2-object-model.md#2-49)). Issue
[#1612](https://github.com/nilres/OpenECraft/issues/1612). Decided in [D-AG06](../decisions.md#d-ag06) and
[ADR 0017](../../adr/0017-macros-as-component-classes.md); gap
[AG-06](../../architecture/coverage.md#ag-06-rule-based-configuration-component-classes-instances-generation-adr), design
[configuration.md](../../architecture/configuration.md). It builds on [plan 2.49](2-49-macro-classes.md), which holds the
class, its parameters and the placed macro.

Written by Computer A. Cited code is `master` at `fd154e5f3`. None of 2.49's code is merged yet: what is said about
it is its plan, and for its PR 1 also the unmerged code (#1558).

## Done-when

1. A sample configuration generates a project from parameters (PR 4).
2. Every generated object names its rule (PR 1 for today's configurator, PR 4 for configurations).
3. A change regenerates only what it reaches: every other object keeps its ID and content (PR 5).

## What exists today

- **The configurator.** `Project::configuration` holds options and rules (`crates/openecraft-model/src/model/config.rs:10`).
  A rule inserts a page macro, in a variant and with values, when its condition holds. Conditions have a syntax of their
  own, `STARTER=DOL & LINE!=2` (`Configuration::holds`, line 54).
- **Generating.** `config::generate` (`crates/openecraft-core/src/config.rs:62`) deletes every page with `Page::generated`
  (line 74) and inserts all of them again. The command line runs it with a library file (`generate_pages`,
  `cli/src/tools/config.rs:326`), the editor with the library of the computer
  (`crates/openecraft-panes/src/app/config_ui.rs:71`).
- **Other users of the conditions.** Model options (`crates/openecraft-model/src/options.rs:615`) and the pages of project
  templates (`crates/openecraft-core/src/project_templates.rs:239`) read `Configuration::holds` too.
- **Report blocks** already do what is wanted here: `report_blocks::generate`
  (`crates/openecraft-core/src/report_blocks.rs:602`) finds its pages by a key, keeps their IDs, names and places, adds
  what is missing and removes what is left over.
- **Dry run.** `preview_batch` (`crates/openecraft-api/src/output.rs:317`) runs commands on a copy and lists the changes of
  every object.
- **The expression language** asks its names of a `Resolve` (`crates/openecraft-base/src/format_lang/eval.rs:51`). 2.49 PR 1
  has one for parameters (`Scope` in `openecraft-design`, `macro_class.rs`).

**The gaps.** A page only knows that it was generated, not by which rule. One changed option gives every generated page
a new ID and drops what was drawn or typed on it. A class cannot contain another one. The project does not hold the
macros its rules need.

## Design decisions

1. **A class contains components.** `Macro::components` is a list: a key, the macro, how many, whether it is used, and
   its values. `children`, the word of configuration.md, is taken: in 2.49 it names the items of a drawing. A macro
   without components changes nothing.
2. **What is generated is the drawing of the macro.** A component whose macro holds a page gives a page. A macro without a
   drawing only groups others. `outputs` is not needed for that and comes with the first other kind of output (F28.6 to
   F28.8). A component whose macro holds a part of a page is refused with a message: placing it on a page is F28.5.
3. **Rules are expressions of the format language** over the parameters of the containing class: `count`, `enable`,
   `values` and `structure`. `index` is the number of the component, from 1. A component sees only what it is given, so
   its result depends on its values alone. `parent`, `children()`, `data()` and project options come with
   [F28.3](../phase-4-parity/28-engineering-configuration.md#f28-3).
4. **A rule can choose the macro.** `macro` may hold a placeholder, `{starter}`, of a parameter of the new kind `macro`. Such a
   parameter must list its values, so that the project knows which macros it needs.
5. **The tree is computed, never stored.** `component_tree` resolves a class with its values. The path of a component is its
   name in it: `pump[2]/starter`; the root is empty. A class that contains itself, directly or through others, is refused
   when it is saved, and a tree of more than 1,000 components when it is resolved. A failing rule stops its own component
   and those below; the others are generated. Its pages stay as they are: an error is not a switched-off component.
6. **An instance is a record of the project,** `Configuration::instances`, not of a page: name, macro, given values, structure
   identifiers, section and pins. This answers what 2.49 left open. Values are those somebody gave, as in 2.49. A pin
   is set for one component by its path and wins over `enable`: `on`, `off` (with everything below it), or `detached` (its
   page is the user's and is not generated; what is below goes on, PR 7).
7. **The project holds every macro an instance reaches,** also those without parameters, which 2.49 does not keep. They are
   found through `components` and the values of `macro` parameters. Their items get keys when they are stored
   (`name_children` of 2.49 PR 1), since a plain macro has none. Generating then needs no library file and is an ordinary
   command.
8. **Provenance is on the page and on the macro box.** `MadeBy` has the instance and the path. The rule is the component
   of that path in the class. Each generated page gets one box with its macro, its values and all its items. So every
   object has an answer: an item by its box, a device by the boxes of its symbols, a page by itself. An item in no such
   box was drawn by hand, except the hidden points that numbering sets (`ConnDef::hidden`,
   `crates/openecraft-model/src/model.rs:3679`).

   Only the generator changes such a box. *Update changed macros* skips it, or it would paste the page again and lose the
   edits (`macro_boxes::update_except`), and it is not saved to the library, which would make a window macro of a page
   macro (`save_to_library`).

   *Why not a field on every object,* as configuration.md says: it would be the same two values on each of some 20 kinds of
   records, and every way to add an object would have to set it. The box lists its items already.
9. **A copy has no provenance.** Otherwise the next run would find two pages of one path and change or delete the copy.
   `crates/openecraft-core/src/transfer.rs:573` clears `generated` for the same reason. Moving a page keeps it.
10. **A run compares, it does not replace.** For each component with a drawing, by instance and path:

    | Found | Then |
    | --- | --- |
    | No page | It is inserted after the page before it in the tree |
    | Page, same values, macro and structure identifiers | It is not touched |
    | Page, other values or a newer macro | The change of values in place of 2.49 PR 3, on this page only |
    | Page, other structure identifiers | `ops::set_page_structure` (`crates/openecraft-design/src/ops.rs:2289`), its devices move along |
    | Page, component gone or switched off | It is deleted, with the device data nothing else uses |

    "Same" is measured by what the macro reads: its parameters and placeholders. The box also stores the structure
    identifiers that were generated. A page keeps the name, place and section a user gave it.
11. **Hand edits are never lost without a word.** The box stores hashes of what was generated: of the page as a whole from PR 5
    on, of each child from PR 6 on. Left out are IDs, tags, wire numbers, hidden points and whatever else numbering
    writes, so renumbering is no edit. What a run would overwrite or delete although it was edited stays, and the run
    lists it as a conflict (decided 2026-12-03 in
    [configuration.md](../../architecture/configuration.md#generation-is-one-batch-with-provenance)).
12. **A box records the values its page has,** not those the instance has. A page that could not follow therefore stays
    outdated and is listed again next time. A page that followed except for some edited children (PR 6) notes these in
    its box, so that they are listed until somebody decides. Everything else in the run is done, as one undo step.
13. **No record of a run.** Author, time and command are in the history, the inputs in the boxes. `outdated` is
    computed: the plan of a run is not empty.
14. **Device data goes with the last symbol.** Deleting a page alone leaves the row of its device in the project. It would stay
    in the lists as an unplaced device, and since a paste takes its tag for used (`Project::unplaced_tags`,
    `crates/openecraft-model/src/model.rs:4603`), pump 3 would come back as pump 4. A run removes the row when nothing
    else uses the tag: no other page, no cabinet layout, no cable. A row that was edited stays and is listed.
15. **Today's configurator keeps working.** It is converted by a command, never when a file is opened: its rules name macros of
    the library of a computer, which may be missing there, and option names need not be names of the format language.

## Conflicts

| Case | What a run does |
| --- | --- |
| A property or text was edited, and the run would give it another value | PR 5: the page stays as it is. PR 6: the edit stays, the rest of the page follows |
| An item of the macro was deleted by hand | It stays deleted; the page as in the row above |
| The structure identifiers of the page were changed by hand | They stay; the rest of the page follows |
| A page would be deleted and has edits or items drawn by hand | The page stays |
| A changed value would remove a connection point with a wire drawn by hand | The page stays as it is; the message names the wire (ADR 0017, point 9). Wires of the box are the macro's and change with it |
| A rule of the component fails, or its macro is missing | Its pages stay as they are |
| The page is released, or held by another user | The page stays as it is |
| The page belongs to a switched-off project option ([2.23](2-23-project-options.md)) | It is found (`Project::whole_pages`, `crates/openecraft-model/src/options.rs:205`), not generated a second time, and stays as it is |
| It is the last page of the project | An empty page takes its place, as today |

PR 7 adds the decision of a person: `replace` takes the generated state, `keep` takes the object out of the generated set.

## Data model

A pump station, a class of the project (`clip` and the parts of 2.49 left out):

```json
{
  "name": "Pump station",
  "parameters": [
    {"name": "pumps", "kind": "number", "default": "2", "values": ["1", "2", "3", "4"]},
    {"name": "power", "kind": "number", "default": "4"},
    {"name": "heater", "kind": "bool", "default": "false"}
  ],
  "components": [
    {"key": "supply", "macro": "Supply"},
    {"key": "pump", "macro": "Pump feeder", "count": "pumps",
     "values": {"number": "index", "variant": "if(power > 5.5, \"SD\", \"DOL\")"},
     "structure": {"location": "join(\"\", \"P\", index)"}},
    {"key": "heater", "macro": "Heater", "enable": "heater"}
  ]
}
```

Its instance, in `data/configuration.json`:

```json
{"instances": [{"id": 412, "name": "Station north", "macro": "Pump station",
  "values": {"pumps": "3"}, "structure": {"function": "PU1"}, "pins": {"pump[2]": "off"}}]}
```

It gives three pages, `supply`, `pump[1]` and `pump[3]`. The page of the last one and its box hold
`"made_by": {"instance": 412, "path": "pump[3]"}`. A component takes the structure identifiers of the component above it
where it sets none. The page has them before the macro is pasted, because the paste moves the tags into them
(`ops::paste`, `crates/openecraft-design/src/ops.rs:1470`).

| Record of configuration.md | Here |
| --- | --- |
| `children` (class, count, bindings, `enable`, sort key) | `Macro::components`; the order of the list is the sort key |
| `config_instance`, `config_value`, `config_pin` | `Configuration::instances` with `values` and `pins` |
| Provenance field on every object | `MadeBy` on the page and the box; no batch ID, no hash of the inputs (decisions 8 and 12) |
| `config_generation`, `state` | Not stored (decision 13) |
| `extends`, `abstract`, `checks` of a class | [F28.1](../phase-4-parity/28-engineering-configuration.md#f28-1), whose done-when tests them |
| `interfaces`, `slots` | [F28.2](../phase-4-parity/28-engineering-configuration.md#f28-2), likewise |
| `outputs` | With the first output that is no page: [F28.6](../phase-4-parity/28-engineering-configuration.md#f28-6) to F28.8 |

Places a new field must reach, each with a test:

- `Configuration::is_empty` (`crates/openecraft-model/src/model/config.rs:40`) decides whether the configuration is
  written at all (`crates/openecraft-model/src/model.rs:263`). It must know the instances, or a project with instances
  and no options loses them on save.
- Instance IDs join `Project::ids_off_pages` (`crates/openecraft-model/src/identity.rs:27`), so that no ID is given twice. A
  renumbering of a working copy reaches `MadeBy::instance` by itself, as it does every number that is an ID
  (`renumber_json`, `crates/openecraft-model/src/working_copy.rs:618`).
- The configuration is one field for undo and for the project server (`crates/openecraft-core/src/collab.rs:1265`). The
  merge in git takes instances one by one, since they have an `id` (`crates/openecraft-core/src/storage/merge.rs:795`).

## Older files

- **Projects without instances** are written as before, byte for byte. Classes without components too.
- **Projects with instances or provenance.** Every project is written in format 2026.12.22 (`NEWEST_FORMAT`,
  `crates/openecraft-model/src/model.rs:173`), which is not released and which 0.1.7 refuses. PRs merged before that
  release need no new format. After it, a project that has any of the new records needs the next one.
- **Pages generated before PR 1** have the mark and no rule. The first run replaces them, as every run does today.
- **A macro library with components** in 0.1.7: read without them, and they are gone when it saves the library, as with the
  parameters of 2.49.

## Speed

A project without instances takes no new step when it is opened, drawn or analysed. Finding generated pages is one pass
over the pages, so no index is kept. A run changes only the pages it has to; the test of PR 5 counts them. Not measured
yet; PR 5 holds a change of one value in a configuration of 200 pages to 500 ms with a test
(`openecraft_base::timing::limit`).

## Pull requests

New commands belong to the plugin `configurator` (`crates/openecraft-api/src/builtin/config.rs:11`), so the editor, the
command line and the MCP server have them. Each PR brings its texts and documentation in four languages.

### PR 1: Generated pages name their rule (M)

*Needs nothing of 2.49.*

- `MadeBy` on `Page` and `MacroBox`. `Rule::key`, a word that stays when other rules are added or removed; `add_rule`
  gives it, and a run gives it to rules without one. For today's rules the instance is 0 and the path is the key.
- `config::generate` gives each page a box, keeps the pages whose macro, variant and values are the same, and replaces the
  others as today, with what was changed on them. The box holds the values the macro reads (`Macro::placeholders`), not all
  options, which every rule gets today: otherwise any option would change every page.
- *Generated by the configurator* in the page properties, switched off, takes the provenance away. Updating and saving macro
  boxes leave generated ones alone (decision 8).
- The command `made_by`: the rule of a page, an item or a device, or all objects of a rule. Copies lose the provenance. No
  dashed frame is drawn around a generated page.
- Done when: each object of the pages of two rules names its rule, also after saving and opening and after a third rule is put
  before them; changing an option only one rule reads leaves the other page equal, with its ID and an edit on it; a
  copied page has no rule and survives the next run.

### PR 2: Components and their tree (M)

*Needs 2.49 PR 1.*

- `Macro::components`, the parameter kind `macro` and `component_tree` in `openecraft-design`, with the limits of decision 5.
  `define_macro` takes components and checks them: unknown macros and parameters, a class in itself, names that are no
  words. A parameter of such a class may not be called `index`.
- The command `show_component_tree`: for a macro of a library with values, each component with its path, macro, values, state
  and error. It changes nothing.
- Done when: the pump station gives the right tree for one, two and four pumps, with and without heater, and star-delta above
  5.5 kW; a class that contains itself through another one is refused; a failing rule is named and its neighbours resolve.

### PR 3: Instances (M)

*Needs PR 2 and 2.49 PR 2 (the project keeps its macros).*

- `Configuration::instances` and the commands `create_config_instance`, `set_config_values`, `pin_component`,
  `list_config_instances` and `delete_config_instance`. Values are checked as when a macro is inserted.
- Creating an instance stores the macros it reaches in the project (decision 7). `verify` names a macro that is missing,
  a path of a pin that is gone, and a `MadeBy` without its instance.
- Done when: an instance survives saving, opening, a copy of the project and a merge in git with another instance added on
  the other side; it resolves on a computer without the library; each command is one undo step.

### PR 4: Generating a configuration (M)

*Needs PR 1 and PR 3.*

- `generate_configuration` inserts the pages that are missing, in the order of the tree, with structure identifiers,
  section and provenance, as one undo step. Pages that are there are not touched; those that no longer fit are listed as
  outdated.
- `delete_config_instance` asks for `keep` (the pages lose their provenance) or `delete` when there are generated pages.
- Done when: the pump station in an empty project gives its pages; every page, item and device answers `made_by` with instance
  and path; a second run makes no operation; one undo gives the project from before.

### PR 5: Regenerating (M)

*Needs PR 4 and 2.49 PR 3 (values change in place, children by key).*

- The table of decision 10, the hash of the page, the device data of decision 14 and the cases of *Conflicts*. A page
  with any edit stays whole and is listed. The answer of the command lists what was inserted, changed and deleted, and
  the conflicts.
- Asked of 2.49 PR 3: its change in place also takes a macro that has placeholders and no parameters, and refuses only
  for wires that are not in the box. If it cannot, this PR adds it.
- Done when: after `power` of one pump station goes from 4 to 7.5, its pump pages show star-delta with their IDs and
  tags and the wires that lead elsewhere, and every other page and device is equal to before, in a project with two
  instances and a page drawn by hand; one pump less deletes one page and its device from the lists, and one more brings
  it back with the same tag; numbering the wires makes no conflict; each case of *Conflicts* has a test.

### PR 6: Edited children and the plan of a run (M)

*Needs PR 5.*

- A hash for each child and one for the other items. An edited child stays, the rest of the page follows; the function
  of 2.49 PR 3 gets the children it has to leave alone.
- `dry_run` answers with the plan: pages to insert, change and delete, and the conflicts with their reason. The changes
  of single objects come from `preview_batch`.
- The check `configurations`: instances whose pages are outdated, and rules that fail.
- Done when: a pump page with an edited function text turns to star-delta and keeps the text, which is listed; the dry run
  names exactly what the run then does; the check finds an outdated instance.

### PR 7: Deciding conflicts (S)

*Needs PR 6.*

- `generate_configuration` takes `replace`, a list of objects, and `detach_generated` takes objects or pages out of the
  generated set. A page taken out is not generated again: its component is pinned as `detached` in the same step.
- Done when: an edited text is replaced by one run and kept for good by the other way, without being listed again.

### PR 8: Convert the configurator (S)

*Needs PR 5.*

- `convert_configurator` makes one class and one instance of the options and rules: an option becomes a parameter, a rule a
  component, its condition an `enable`. It is refused, with the names, when a macro is missing. Options whose names are no
  words of the format language get new ones, and the answer lists them.
- Generated pages of PR 1 change to the new instance and keep their IDs. The options stay while a model option reads them.
- Done when: a project with three rules converts, the next run makes no operation, and undo brings the rules back.

### PR 9: Pane and example (M)

*Needs PR 7 and 2.49 PR 5 (parameters as fields).*

- The configurator pane lists the instances with their parameters as fields, the tree with switches for the pins, the plan with
  its conflicts, and *Generate*.
- The pump station is an example project (`sample::EXAMPLES`).
- Done when: a harness test creates the pump station, generates it, changes the number of pumps, sees the plan and generates
  again, all in the pane; the example passes all checks.

### Order and what can start now

```text
2.24 PR 1 ─────────────────────────────┐
2.49 PR 1 → 2.24 PR 2 ┐                │
2.49 PR 2 ────────────┴→ 2.24 PR 3 ────┴→ PR 4 ┐
2.49 PR 3 ─────────────────────────────────────┴→ PR 5 → PR 6 → PR 7 ┐
                                                   └→ PR 8           │
2.49 PR 5 ───────────────────────────────────────────────────────────┴→ PR 9
```

- **Now:** PR 1. It and 2.49 PR 1 both change the line of `config::generate` that inserts the page and `macro_boxes::record`;
  whichever is merged second has a small conflict there.
- **With 2.49 PR 1:** PR 2, also stacked on it.
- **With 2.49 PR 2 and PR 3:** PR 3 to PR 5. The done-when of the item is reached with PR 5.

PR 4 to PR 7 cover most of the done-when of F28.4, which can shrink then.

## Not in this item

| Work | Where |
| --- | --- |
| Inheritance, abstract classes, lists and maps as parameters | [F28.1](../phase-4-parity/28-engineering-configuration.md#f28-1) |
| Interfaces, slots, plugs and sockets | [F28.2](../phase-4-parity/28-engineering-configuration.md#f28-2) |
| More functions in rules, reading other components | [F28.3](../phase-4-parity/28-engineering-configuration.md#f28-3) |
| Project properties from parameters, structure from the mechatronic tree, combined commands | [F28.4](../phase-4-parity/28-engineering-configuration.md#f28-4) |
| Parts of pages placed on a generated page | [F28.5](../phase-4-parity/28-engineering-configuration.md#f28-5) |
| 3D layout, PLC data, text files | [F28.6](../phase-4-parity/28-engineering-configuration.md#f28-6), [F28.7](../phase-4-parity/28-engineering-configuration.md#f28-7), [F28.8](../phase-4-parity/28-engineering-configuration.md#f28-8) |
| Instances from a table, data sources | [F28.9](../phase-4-parity/28-engineering-configuration.md#f28-9) |
| Class editor and forms | [F28.10](../phase-4-parity/28-engineering-configuration.md#f28-10) |
| Runs as a job or on a server | [F28.11](../phase-4-parity/28-engineering-configuration.md#f28-11) |

## Assumptions

Open for the maintainer. The pull requests take the recommended answer.

1. **Do inheritance and slots wait for F28?** Example: "Pump with heater" as a subclass of "Pump". Recommended: yes;
   F28.1 and F28.2 have them with their tests, and a component switched by a parameter does the same until then.
   Building them here adds two pull requests of size M and delays nothing else.
2. **Is it enough that the box names the rule?** Example: the wire between -Q1 and -M1 has no field of its own; asked
   for its rule, it answers `pump[2]` through its box. Recommended: yes. A field on each object is the wording of
   configuration.md and costs more in every file.
3. **Does a copied page stay generated?** Example: the page of pump 2 is copied to make a special pump. Recommended: no,
   the copy belongs to the user. configuration.md says that provenance travels with a copy; then the next run would find
   the path twice.
4. **What if a user deletes a generated page?** Example: the page of pump 3 is deleted and the configuration generated again.
   Recommended: it comes back, since the configuration still has three pumps; `pin_component` leaves it out. An item
   deleted on a page stays deleted, because there is no switch for it.
5. **Who wins if a text was edited and its rule changes?** Example: "Pump 2" was changed to "Kitchen pump", then the rule gives
   "Pump 2, 7.5 kW". Recommended: the edit, listed as a conflict. For a single placed macro 2.49 recommends the other way,
   because there a user changes one macro in front of them; a run changes many pages at once.
6. **Which pump goes when there is one less?** Example: four pumps become three. Recommended: the last. To take out the second,
   it is pinned off, and the others keep their pages. Names instead of numbers need lists (F28.1).
7. **Does a run stop at a conflict?** Example: one of 40 pages is released. Recommended: no; 39 pages follow, one is listed and
   stays outdated. Today a released page stops the whole run, and PR 1 leaves that as it is.
8. **Is today's configurator converted when a project is opened?** Example: a project with five rules whose macros are
   on another computer. Recommended: no, by command. configuration.md plans an upgrade step, which could not find these
   macros.
9. **Does the data of a device go when its generated page goes?** Example: pump 4 is taken away; -M4 has a part and is
   on no other page and in no cabinet. Recommended: yes, or it stays in the parts list. Deleting a page by hand leaves
   it there today, and that does not change.
