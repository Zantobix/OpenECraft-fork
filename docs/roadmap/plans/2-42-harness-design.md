# Plan 2.42: Harness and cable design in the editor

Roadmap item [2.42](../phase-2-object-model.md#2-42) (XL, needs [2.26](../phase-2-object-model.md#2-26),
[2.27](../phase-2-object-model.md#2-27) and [2.29](../phase-2-object-model.md#2-29)). Issue
[#1613](https://github.com/nilres/OpenECraft/issues/1613). Decided in [D-AG26](../decisions.md#d-ag26) and
[ADR 0013](../../adr/0013-harness-design-in-editor.md) (gap
[AG-26](../../architecture/coverage.md#ag-26-scope-of-harness-and-cable-design-adr)): part of the editor, on the 3D
layout, the routing and the lines. Target design: [harness.md](../../architecture/harness.md). Today for the user:
[harness-interface.md](../../harness-interface.md).

Written by Computer A. Cited code is `master` at `4741a7bb7`, read and not run.

## Done-when

A sample harness is designed on the 3D layout, routed, and its manufacturing data derives from it, covered by a test.
[PR 6](#pr-6-the-designed-bundle-gives-routes-and-lengths-m) gives this. PR 7 to PR 12 complete it for the user.

**Most of it does not wait for 2.29.** Only [PR 12](#pr-12-cables-cores-and-shields-in-a-harness-m) does: the rest reads
cables through `Connection::cable` and `core`, which take their values from the core rows on `master` already
(2.29 PR 3a and 3b). See [Order](#order).

## What exists today

A harness is stored, listed, drawn and exported. It is not designed: what a user changes in its bundle hardly reaches
what is made.

- **The record.** `Harness` (`crates/openecraft-model/src/model/harness.rs:10`) has a numeric ID, a tag, a part, a field
  length, its `connections` (pairs of connection points, bound to their devices by ID), nodes, segments, protections,
  fixings, end treatment and further parts.
- **The topology.** `topology::build` (`crates/openecraft-design/src/harness/topology.rs:174`) takes the stored nodes and
  segments, or derives them from the 3D routes of the panel layout (`derive`, line 361), or makes a star (`star`, line
  484). `store` (line 180) writes the derived one into the harness for editing.
- **The search.** `topology::shortest` (line 261) is a Dijkstra of its own. The cabinets and the plant share another one
  since 2.27 PR 4: `shortest::reach` (`crates/openecraft-design/src/shortest.rs:53`).
- **Wires and lengths.** `harness::wires` (`crates/openecraft-design/src/harness.rs:220`) lists the wires with their length.
- **Commands.** The plugin `harnesses` (`crates/openecraft-api/src/builtin/harnesses.rs:33`) lists, stores, clears and edits
  the topology, protections, fixings, ends and parts. `harness_nailboard` is in the plugin `wiring`
  (`builtin/wiring.rs:44`).
- **Exports.** KBL (`crates/openecraft-harness-formats/src/kbl.rs:298`), the harness interface and the wire processing list
  (`harness_export.rs:59` and `:173`), the wire machine formats, glTF and JT.
- **The editor.** The harness window (`crates/openecraft-panes/src/app/harness_ui.rs:85`) with a flat preview of the topology,
  tables of protections, fixings and ends, and the exports.
- **The sample.** The demo has the door harness `-WH1` of `+CAB1` (`crates/openecraft-core/src/sample.rs:526`), with a
  derived topology.

**The gaps**

1. **The bundle does not decide the length.** A stored topology gives the length only of wires the panel does not route
   (`harness.rs:250`, `filter(|(_, w)| !w.routed)`). The wires of `-WH1` are routed in the panel: its bundle can be made
   half a metre longer, and every cut length stays. The wires also stay in the cable ducts and count in their fill.
2. **A node stands nowhere in particular.** Positions are coordinates of the whole layout. `lineup::positions`
   (`crates/openecraft-design/src/panel/lineup.rs:83`) puts the enclosures side by side, so a cabinet to the left that gets
   200 mm wider moves the cabinet and leaves the stored bundle behind. A connector node does not follow its device either.
3. **Nodes, segments, protections and fixings have texts as IDs** (`N1`, `S1`). The merge driver merges a list by numeric
   IDs only (`by_id`, `crates/openecraft-core/src/storage/merge.rs:848`): two branches that each move another node conflict in
   the whole list. A routing rule names its duct or path by number (`RouteStep::object`,
   `crates/openecraft-model/src/model/routing3d.rs:315`), so it cannot name a segment. And a number is used again after a
   delete, or by storing the topology again: a clip on `S3` then sits on another segment.
4. **The nailboard ignores the bundle.** `nailboard::from_wires` (`crates/openecraft-core/src/nailboard.rs:63`) always draws a
   star from the lengths of the wires, with a stored topology too.
5. **Two answers for one wire end.** The exports take terminal and stripping length from the harness (`end_parts`,
   `harness.rs:28`), the report *Harness data* from the panel (`crates/openecraft-analysis/src/reports.rs:1283`). A
   terminal set with `set_harness_end` is in the machine file and not in the report.
6. **The bill of materials has only the part of the finished harness** (`reports.rs:730`): no protection, fixing, terminal,
   seal or further part of it.
7. **No command makes a harness** or puts a connection into it. Only the editor does (`harness_ui.rs:341`,
   `properties_panel/steps.rs:302`).
8. **The 3D view does not show it.** The bundle is in the exported glTF, not in the editor.
9. **Every reader builds the topology again**, and *Harnesses* and *Harness data* are on the list of what reads the whole
   project (`openecraft/src/conventions/reads_everything.txt:10` and `:45`). The harnesses are part of the `rest` input of
   the netlist queries (`crates/openecraft-design/src/netlist/queries.rs:316`) and of the panel queries (`bare`,
   `crates/openecraft-core/src/analysis/queries.rs:87`), so a moved node computes the wiring of every line-up again.
10. **A cable counts as its cores.** `bundle_diameter` (`harness.rs:287`) adds up single wires, so a cable of four cores
    fills the bundle without its sheath.

## Design decisions

1. **The present record is extended.** `Harness` stays the unit, in `Project::harnesses`. There are no tables `route_node`
   and `route_segment` beside its nodes and segments, as decided for [2.26](2-26-layout-space.md#design-decisions) and
   [2.27](2-27-routing-networks.md#design-decisions).
2. **A harness is no line.** It refers to wires and cables, and they stay what they are:
   [harness.md](../../architecture/harness.md#units) makes it an object of its own kind. This answers open question 1 of
   [plan 2.29](2-29-lines.md#open-questions-for-the-maintainer), so 2.29 PR 4 has nothing to move for harnesses.
3. **A designed harness has a space.** `Harness::space` names the enclosure (cabinet or room) it is laid out in, by ID, as
   `ControlPoint::enclosure` does. Nodes and curves are then coordinates of that enclosure: x right, y down, z from the rear
   wall. A harness without a space works as today in every respect. So the space is also the switch that keeps the results
   of older projects.
4. **A connector stands where its device stands.** A node can be mounted on a panel item (`Node::item`). Its position is
   then computed from the placement: the middle of the connection points in use, with the door closed. `pos` keeps the last
   place and is used only when the item is gone, which the check reports. A node of a device that is not placed (a motor in
   the plant) is put by hand, as today.
5. **The bundle decides, and only once.** In a designed harness a wire runs from its connection point straight to the node of its
   device, through the segments, and straight from the last node to its other connection point. Its length is that way with
   the set segment lengths, plus the wire reserve of the layout. A segment from the door into the cabinet also gets the loop
   round the hinge (`DOOR_LOOP`, `crates/openecraft-design/src/panel.rs:112`), unless its length is set. The wiring of the
   panel takes this length and way, so the
   wire list, the panel wiring, the exports and the reports say the same.
6. **It leaves the ducts.** Such a wire is not laid in ducts and does not fill them. Where a segment itself lies in a duct,
   its wires fill that duct there, as the stretches of a drawn path do.
7. **What the bundle cannot route stays visible.** When an end has no node or no way leads to it, the wire is laid by the
   panel as today, and the check says why. It never gets a guessed length.
8. **One search and one list of rules.** The bundle uses `shortest::reach`. A segment can be closed. A wire is sent another way
   by a [routing rule](2-27-routing-networks.md#routing-rules) that names segments; there is no pin of the harness. Control
   points, a frozen route and rules that name ducts do not act on a bundled wire. They stay stored, the check names them,
   and they act again when the harness is released.
9. **Every node, segment, protection and fixing has a numeric ID.** `N1` and `S1` become its name. Commands, the JSON interface
   and KBL keep reading and writing the name, so no script changes.
10. **Assigned connections keep their key until [2.43](../phase-2-object-model.md#2-43)**, as decision 9 of plan 2.27 has it
    for rules. [Plan 2.20](2-20-connections.md) leaves the move to 2.42; doing it now would write the files in a new form
    twice. The present key follows a rename already.
11. **Derived, never stored**: the way and length of a wire, the diameter of a segment, the connector positions, the
    nailboard, the parts list, all exports. The route in a designed harness reads the harness, its connections, the
    placements and the rules, and never the wiring or the 3D routing. The wiring reads it, so there is no circle.
12. **Undo.** Every change is one command and one step. A bundle made from a proposal is one step.

### Example

The harness `-WH1` joins six devices on the door of `+CAB1` with the plate. The user places it in `+CAB1`: the nodes of `-S1` and
`-X1` stand at the devices, and the bundle between them is proposed from the present routes. A segment is led round the
hinge and set to 450 mm. Every wire through it gets that length at once, in the processing list too. `-S1` is moved 80 mm:
its node goes along, and the wires get longer. One wire is to stay out of the short segment: a rule *avoid S4* sends it the
other way, and both diameters change.

### How an edit reaches the results

| Edit | Computed again |
| --- | --- |
| A node, segment or set length of a designed harness | The routes of that harness; the wiring of the line-ups its wires start in; the fill of ducts they left, entered or lie in |
| The same without a space | The data of that harness only |
| A device with a connector moved | The harnesses with a node on it, and its line-up as today |
| A protection, fixing, end or further part | The data of that harness and the parts list; no wiring |
| A routing rule that names a segment | The harness of the wire |
| A connection made, changed or deleted | Every harness and every line-up, as today for the line-ups; what comes out equal goes no further |

## Older projects

- **A harness without a space gives the results it gives today**: topology, lengths, fill, exports. PR 1 to PR 5 compare them for
  the demo and every example project. Nothing gets a space by itself.
- **The IDs are given once, on load** (PR 3), as bus systems and PLC stations got theirs. A reference to a segment that is
  not stored keeps its text, works by name as today and is reported. Two branches that both convert the same file give the
  same nodes different IDs, and their merge reports a conflict; the changelog says to merge before the update.
- **Results that change on purpose:** the report *Harness data* shows the end treatment of the harness (PR 1), and the bill of
  materials lists the material of a harness that has no part of its own (PR 7). Both are in the changelog.
- **The format.** Every project is written in `NEWEST_FORMAT` since 2026.12.22, so 0.1.7 refuses the new fields instead of
  dropping them. Each new field gets its line in [versions.md](../../architecture/versions.md). If 2026.12.22 is released
  before PR 3, PR 3 needs a new format, because an ID changes from text to number.
- **The JSON interface** stays version 1: `id` is the name, `length_source` keeps its values, new fields are additions.

## Speed

Nothing in this plan is measured. Targets for one harness of 200 wires and 60 segments, in a project with 20 harnesses, in an
optimised build:

| After | Target |
| --- | --- |
| A moved node, until the routes and lengths of the harness are there | 5 ms |
| The same, until its line-up is wired again | the target of [plan 2.27](2-27-routing-networks.md#speed) (200 ms) |
| Another harness | nothing computed |

PR 1 and PR 6 measure them and hold them in a test with `openecraft_base::timing::limit`.

## Pull requests

### PR 1: Harness data as queries (M)

- The harnesses become an input of their own, one for each harness, and leave both `rest` inputs. The netlist queries
  read which connections are assigned to which harness, and nothing else of it.
- The queries `harness_wires(id)` and `harness_topology(id)`, which read the wiring and the 3D routing as today. The
  commands, the check, the report, the nailboard, the
  exports and the editor read them.
- The end treatment comes from `end_parts` everywhere (gap 5).
- The check *Harnesses* and the report *Harness data* declare what they read and leave `reads_everything.txt`, which the
  [order of phase 2](../phase-2-object-model.md) asks of the first pull requests of an item.
- Done when: in the demo and every example the queries equal the present functions, an edit of one harness computes no other
  harness and no wiring, and a terminal set on a harness is in the report and in the processing list.

### PR 2: Commands that make a harness (S)

- `create_harness`, `edit_harness` (tag, description, part, field length), `delete_harness` and `assign_harness` (connections by
  their two ends, to a harness or to none). The editor uses them.
- Done when: a script makes a harness, puts three connections into it and exports it, and undo takes back each step.

### PR 3: Numeric IDs for nodes, segments, protections and fixings (M)

- `id: u64` and `name` on the four records. `Segment::start` and `end`, `Protection::segment`, `Fixing::segment` and
  `ExtraPart::node` refer by ID.
- The conversion on load. A name is unique in its harness; an ID is never given again. The IDs are among those of the project
  (`object_ids`, `crates/openecraft-model/src/identity.rs`), and a copy gets new ones.
- A protection without a segment covers all of them. A reference that finds no segment is kept apart from that, so a sleeve
  whose segment is gone never covers the whole harness.
- Storing the topology again keeps the ID of a node with the same connectors and of a segment between the same nodes.
  A protection or fixing on one segment of a derived topology stores the topology first, as `set_harness_node` does.
- Done when: an old project loads, saves and reloads with equal exports from a folder and from a file; two branches that move
  different nodes merge without a conflict; a clip stays on its segment after the topology is stored again.

### PR 4: One search, closed segments and rules (M)

- `topology::shortest` gives way to `shortest::reach`, with ties broken by ID. The old function stays in the tests to compare.
- `Segment::closed`. A step of a routing rule can name a segment.
- The check `route_rules` knows segments: a step is reported when its segment is gone or closed, when it names a duct
  while the wire runs in a designed bundle, or a segment while it does not.
- Done when: the routes of every example are equal except for ties; a closed segment is not used; a rule sends one wire
  the longer way, and deleting that segment reports the step and lays the wire the short way.

### PR 5: A harness stands in a space (M)

- `Harness::space` and `Node::item`. The connector position from the placement, on the plate, a wall, a plane and the door, and
  for a device in a neighbour of the line-up or in a cabinet of the room.
- `place_harness` gives a harness its space: stored coordinates are converted from the layout to the enclosure, a harness without
  a topology gets the derived one as proposal, and its connector nodes are mounted on their devices. `release_harness`
  goes back.
- The check: the space is gone, the item of a node is gone, a device is in no space the harness can reach.
- Wires the panel routes keep their length and way. Wires it does not route take theirs from the stored topology, as today,
  and placing a harness stores one.
- Done when: a cabinet to the left gets wider and the bundle stays in its cabinet; a device is moved and its node goes along;
  placing and releasing a harness gives back equal positions.

### PR 6: The designed bundle gives routes and lengths (M)

- Decisions 5 to 8: the query `harness_routes(id)` for a designed harness, which the wiring of a line-up reads for its own
  connections; these wires are left out of the ducts and of the 3D router; the fill where a segment lies in a duct.
- **Cores of a cable wait for PR 12.** Until then they show in the bundle, but their cable is laid and measured as today, so
  that a cable never has two lengths. The check says so.
- `length_source` says `topology` for them. *Panel wiring* and the wire list show the same length.
- **The test of the roadmap:** `-WH1` of the demo, in a copy, is placed in `+CAB1`. A segment is moved and one set to a length, and
  a clip and a sleeve are added. The routes, the lengths, the processing list, KBL, the harness interface and the duct fill
  follow each edit. Before the first edit, every wire over the hinge has its loop in its length. The project reloads equal
  from a folder and from a file, and undo gives the first result.
- Done when: that test passes, an end without a node is laid by the panel and reported, and the speed targets hold.

### PR 7: The material of a harness (S)

- A query for the parts of a harness: terminals, seals, cavity plugs, protections by the length they cover, fixings and
  further parts, each once, also where the panel wiring counts the same ferrule already.
- The bill of materials: a harness with a part of its own counts as that part, one without counts its material. A project
  setting chooses the part, the material or both, as EPLAN has it (E-09-086).
- Done when: a harness without a part lists its sleeve in metres and its terminals once; the same harness with a part lists
  only that; the setting *both* lists both.

### PR 8: The nailboard follows the topology (M)

- `nailboard::layout` draws the segments of a stored topology with their branches, lengths, diameters, protections and nails at
  the nodes. The star stays for a harness without one.
- The result of a command and an exporter, as today. The page with stored edits is
  [F27.14](../phase-4-parity/27-harness-cable-prod.md#f27-14).
- Done when: a harness with two branch points shows both, each segment with its set length; a star harness is drawn as today.

### PR 9: The bundle in the 3D view (M)

- The segments as tubes of their diameter with protections, fixings and nodes, from the shapes the glTF export uses
  (`solids`, `harness_export.rs:311`), which move to a crate both can read. The wires of a designed harness are drawn in it.
- Choosing a wire marks its way; choosing a segment shows its wires, length and diameter in the properties. Harnesses
  can be hidden.
- Done when: a harness test chooses a segment in the 3D view and sees its wires, and a moved device takes its end of the
  bundle along.

### PR 10: The bundle edited in the 3D view (M)

- Move a node or a point of a curve, split a segment at a point, join two, draw a new segment from node to node, put a
  protection or fixing on a segment, close it, send a wire through it (which writes a rule). Each is a command, and the view
  calls it.
- A node or a fixing goes onto the points of [2.26 PR 4](2-26-layout-space.md#pr-4-points-on-plates-planes-and-other-supports-m).
- Done when: a harness test splits a segment, drags the new node onto the corner of a plate, sees the cut lengths change and
  takes it back with undo.

### PR 11: Harness navigator (S)

- A pane of harnesses with their connectors, wires, protections, fixings and parts, as a view definition of
  [2.41](2-41-views.md) (E-09-087). Choosing a row chooses the object on the page and in 3D.
- Done when: the view updates after an edit without a rebuild, and a wire is found from its harness and back.

### PR 12: Cables, cores and shields in a harness (M)

- A cable is assigned as a whole, with all its connected cores. It counts once in the bundle, with its own outer diameter
  (`cable_diameter`, `crates/openecraft-design/src/routing3d.rs:439`). It runs in the bundle now, with one length for all
  cores.
- Colour and cross-section of a wire come from the values of the core. A shield is listed at its cable in the harness interface
  and in KBL.
- Done when: a cable of four cores and a shield is put into a harness, its segment has the diameter of the cable, its cores
  have the same length, and the exports name the shield.

### Order

| PR | Size | Needs from this plan | Needs from other items | Can start |
| --- | --- | --- | --- | --- |
| 1 Queries | M | – | – | Now |
| 2 Commands | S | – | – | Now |
| 3 Numeric IDs | M | – | – | Now |
| 4 Search, closed, rules | M | 3 | 2.27 PR 3 and PR 4 (merged) | After 3 |
| 5 Space | M | 3 | 2.26 PR 3 (merged) | After 3 |
| 6 Routes and lengths | M | 1, 4, 5 | 2.27 PR 2 ([#1555](https://github.com/nilres/OpenECraft/pull/1555), a draft) merged first: both change the wiring | After 1, 4, 5 |
| 7 Material | S | 1 | – | After 1 |
| 8 Nailboard | M | 1, 3 | – | After 1 and 3 |
| 9 Shown in 3D | M | 5, better 6 | – | After 5 |
| 10 Edited in 3D | M | 4, 9 | 2.26 PR 4 ([#1524](https://github.com/nilres/OpenECraft/pull/1524), a draft) | After 9 |
| 11 Navigator | S | 1 | 2.41 (its views are merged) | After 1 |
| 12 Cables | M | 6 | **2.29: the rest of PR 3 (3b-2, 3c) and PR 5** ([#1187](https://github.com/nilres/OpenECraft/issues/1187), Computer C) | After 2.29 |

- [#1613](https://github.com/nilres/OpenECraft/issues/1613) says the code follows after 2.26, 2.27 and 2.29. The split above
  starts earlier, because only PR 12 needs what 2.29 has left. 2.42 is done with PR 12.
- PR 1 and PR 3 change the same files; whichever merges second takes the other in.
- 2.29 PR 3b-2 lists `harness/topology.rs` among the readers it moves. Computer C and whoever builds PR 1 or PR 3 agree on
  #1187 before they change it.
- PR 5 adds the section *Today's records* to [harness.md](../../architecture/harness.md), as 2.26 and 2.27 have it, and PR 6
  brings its [routing](../../architecture/harness.md#routing-of-bundles) in line: rules instead of `route_pin`.

## What others need from it

- [4.15](../phase-4-parity/README.md#4-15) (routing on machine geometry) needs PR 6.
- [F27.8](../phase-4-parity/27-harness-cable-prod.md#f27-8) and [F27.9](../phase-4-parity/27-harness-cable-prod.md#f27-9) (routing
  commands, editing bundles) need PR 4 and PR 6. [F27.1](../phase-4-parity/27-harness-cable-prod.md#f27-1) (units) needs PR 2
  and PR 12.
- [F27.14](../phase-4-parity/27-harness-cable-prod.md#f27-14) and [F27B.1](../phase-4-parity/27b-harness-cable-prod.md#f27b-1) keep
  their edits by the IDs of PR 3 and start from the drawing of PR 8.

## Not in this item

| Work | Where |
| --- | --- |
| Cable units, the kind `cable_assembly`, separators, suggested members, a lock for each harness | [F27.1](../phase-4-parity/27-harness-cable-prod.md#f27-1), [F09.14](../phase-4-parity/09-cables.md#f09-14) |
| Variants and electrical configurations | [F27.2](../phase-4-parity/27-harness-cable-prod.md#f27-2) |
| Part families and their rules, automatic choice of seals and plugs | [F27.3](../phase-4-parity/27-harness-cable-prod.md#f27-3), [F27.4](../phase-4-parity/27-harness-cable-prod.md#f27-4), [F27.10](../phase-4-parity/27-harness-cable-prod.md#f27-10) |
| Task list and further checks | [F27.7](../phase-4-parity/27-harness-cable-prod.md#f27-7) |
| Extra length from a table, slack, tolerances, routing by class | [F27.8](../phase-4-parity/27-harness-cable-prod.md#f27-8) |
| Twists, splices, leading parts with limits, repeated ties | [F27.9](../phase-4-parity/27-harness-cable-prod.md#f27-9) |
| Saved views, cutting planes, scenarios | [F27.12](../phase-4-parity/27-harness-cable-prod.md#f27-12) |
| The flat plane for editing (workdesk) | [F27.13](../phase-4-parity/27-harness-cable-prod.md#f27-13) |
| Nailboard and cable drawing as pages with stored edits | [F27.14](../phase-4-parity/27-harness-cable-prod.md#f27-14), [F27B.1](../phase-4-parity/27b-harness-cable-prod.md#f27b-1) |
| Wire list import, KBL reader, VEC | [F27.15](../phase-4-parity/27-harness-cable-prod.md#f27-15) |
| Report types of a harness | [F27.16](../phase-4-parity/27-harness-cable-prod.md#f27-16), [F27B.5](../phase-4-parity/27b-harness-cable-prod.md#f27b-5) |
| Pages of Cable proD that equal those of Harness proD (E-27-462) | No work of their own: one model serves both, with the rows above |
| Constraints that move parts of a harness | [6.17](../phase-6-beyond.md#6-17) |
| A bundle that leaves its cabinet into the plant network | [F09.12](../phase-4-parity/09-cables.md#f09-12), [F27.8](../phase-4-parity/27-harness-cable-prod.md#f27-8) |

## Risks

- **Two owners of one length.** If a reader takes a length from the ducts and another from the bundle, wires are cut wrong.
  PR 6 therefore puts the length into the wiring itself and tests that every list agrees.
- **Parallel wires** between the same two connection points have one key until 2.43, so they are in the harness together or not at
  all, as today.
- **Fill.** A bundle that runs beside a duct and dips into it fills it only where the segment is drawn inside.
- **Bends are corners.** The length is that of the drawn line, as today; a bend with a radius is a little shorter.

## Assumptions

Open for the maintainer. The pull requests take the recommended answer.

1. **Does a harness stay a record of its own?** Example: `-WH1` holds the cable `-W3`. Recommended: yes, it refers to `-W3`, which
   stays a line. As a line, `-WH1` would be a bundle of bundles, and every reader of cables would have to leave it out.
2. **What makes a harness a designed one?** Example: `-WH1` has a stored bundle in a project of last month. Recommended: only
   placing it in a space; until then the panel gives its lengths. If a stored bundle were enough, cut lengths in existing
   projects would change on opening.
3. **Do the wires of a designed harness leave the ducts?** Example: a door harness hangs in a sleeve beside a duct that its wires
   filled so far. Recommended: yes, the duct gets emptier. A segment drawn in the duct still fills it.
4. **What is the length of a bundled wire?** Example: segments of 300 mm and 450 mm, 40 mm from the node to each connection
   point, 100 mm reserve. Recommended: 930 mm, and 150 mm more where a segment without a set length crosses the hinge of the
   door. Without these parts the wire would be too short.
5. **What does a wire do whose end has no node?** Example: `-S7` is added to the door and its wire to the harness.
   Recommended: the panel lays it as before, and the check asks for a node. The other way is a node made by itself, which
   changes a bundle the user has drawn.
6. **Do nodes and segments get numeric IDs?** Example: two people move `N3` and `N7` in two branches. Recommended: yes, both moves
   merge, and `N3` stays the name everywhere. The smaller way is a merge driver that also takes texts; a routing rule
   could still not name a segment.
7. **What is in the bill of materials?** Example: `-WH1` has a sleeve and 14 terminals. Recommended: its own part if it has one, else
   its material, with a setting for both. Adding the material always would order the parts of a bought harness twice.
8. **Do the assigned connections wait for 2.43?** Example: `-K1` is renamed `-K5`. Recommended: yes, the present key follows
   that already, and the files change their form once.
9. **May the work start before 2.29 is done?** Example: PR 3 is built while Computer C moves the last readers of the wire fields.
   Recommended: yes, all but PR 12, with a word on #1187 about `harness/topology.rs`.
10. **What happens to a wire laid by hand when its harness is placed?** Example: `-K1:2` to `-S1:13` has three control points.
    Recommended: the bundle decides, the points stay stored and are reported, and they act again when the harness is
    released. The other way is that such a wire stays out of the bundle.
11. **Do cables wait for PR 12?** Example: `-W3` with four cores is in the placed harness `-WH1`. Recommended: yes, `-W3` keeps
    its present length until then. With PR 6 alone its cores could get another length than the cable.
