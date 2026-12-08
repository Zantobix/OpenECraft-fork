# ADR 0017: Macros are component classes; symbols are their drawings

| | |
| --- | --- |
| **Status** | Proposed |
| **Roadmap item** | [D-AG05](../roadmap/decisions.md#d-ag05) (gap [AG-05](../architecture/coverage.md#ag-05-options-variants-macros-with-value-sets-and-placeholders-adr)); builds on [ADR 0010](0010-configuration-layer.md) |

## Context

Several requests ask for the same thing in different words:

- EPLAN macros with variants, placeholder objects and value sets ([E-12-012](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md),
  [E-12-053](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md),
  [E-12-059](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md),
  [E-12-061](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md)).
  Variants are limited to the letters A to Z, and a value set is a fixed list with no rules.
- EPLAN's move from symbols to symbol macros ([E-05-027](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/05-symbols.md)):
  users insert a macro that wraps the symbol, and the symbol library stays underneath.
- Residential installations ([#277](https://github.com/nilres/OpenECraft/issues/277), where they are called device families): one device with variants, options and drawings that can still
  be changed after placing; options that change the drawing of a variant, bring accessories and values, and fit only
  some variants; families built on a base family; manufacturer series whose order numbers follow a pattern; 3D
  models that follow the values and sit on a reference of their mounting type.
- Component classes with parameters, rules and generation ([ADR 0010](0010-configuration-layer.md),
  [configuration.md](../architecture/configuration.md)), already accepted.
- Typicals in other trades: a motor starter, an instrumentation loop, a utility bay.

If each gets its own mechanism, users learn four concepts and importers, checks and reports handle four models.

## Decision

**Every placed thing is a macro.** In the code it is the component class of [ADR 0010](0010-configuration-layer.md);
in the user interface it is always called a macro, the word OpenECraft and EPLAN users already know ("class",
"component", "block" and "template" already have other meanings in the editor). Symbols and parts stay separate
library kinds, used by macros. The Insert center shows symbols, macros and presets; whatever is placed becomes a macro
instance underneath.

| Layer | Who works with it | What it is |
| --- | --- | --- |
| Macro (component class) | Everyone | What is placed: parameters, rules, part, connection points, child macros, the symbol of each representation type |
| Symbol | Library authors, in the symbol editor | How one representation type looks: lines, texts, connection points, conditions on its inputs |
| Part | Everyone, as data | What is ordered |

1. **One range, one kind.** A macro with one symbol and no parameters is a plain symbol or symbol macro of today.
   A few parameters and a table of allowed combinations make a macro such as a socket outlet with its variants and options. Rules, child macros and generated pages
   make a motor starter, a loop or a bay. A symbol can be placed on its own: placing it makes the smallest macro for it
   automatically (its function, device and connection points, as the editor creates today), which can later get
   parameters, a part, or be saved as a macro of its own. That smallest macro is not a library item until it is saved
   as one.
2. **No window, symbol or page macros.** EPLAN's three macro types are one thing (its API calls a symbol macro a window
   macro without further members, [E-12-003](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md)).
   Here there is only *macro*. What it holds decides how it inserts: a part of a page is placed at the cursor, one
   device is placed like a symbol, whole pages are added as pages, a layout space goes into the 3D layout. A macro may
   hold any of these, one per representation type.
3. **Parameters** are those of [configuration.md](../architecture/configuration.md): a choice list, number with unit,
   Boolean, text, or a reference to a part or macro. A variant is a value of a choice list, so there is no limit on the
   number of variants and no letter naming. A parameter reaches the objects of the macro through bindings: a binding
   writes a property path of a child (`function.text`, `part`, a symbol input) from an expression over the parameters,
   the `children` bindings of configuration.md extended to properties. This is what EPLAN's placeholders do, for any
   property of any object.
4. **Combinations.** A macro can list its allowed combinations, each with its part; this is what value sets do. Rules in
   the format language ([ADR 0007](0007-format-language.md)) may compute values instead, so large macros need no table.
5. **Symbols declare inputs and carry conditions.** A symbol lists the parameter names it reads, for example `outlets`,
   `usb`, `ip44`. Any of its elements (line, text, connection point) may carry a Boolean expression over those inputs,
   such as `usb` or `poles >= 3`. A macro that uses the symbol supplies the inputs by bindings (point 3): an input reads
   the macro parameter of the same name unless the macro binds it to another expression; a check reports an input
   that is neither. A symbol never knows which macro draws it, so one symbol serves many macros.
6. **Symbols are not macros.** One drawing has several meanings (the same circle is a lamp or a signal), a change of
   standard (IEC to NFPA) swaps symbols under unchanged macros, and EPLAN symbol libraries import one-to-one. Inputs and
   conditions give symbols everything useful from parameters without merging the two.
7. **A placed macro stays live.** Placing a macro with parameters makes a `config_instance` with its values. Changing a
   value in Properties re-resolves the instance and changes its part, accessories, drawings and connection points in one
   operation batch ([ADR 0002](0002-operations-write-path.md)). A small macro re-resolves at once; a large one runs as a
   job (ADR 0010). A placement without parameters stores what the editor stores today and no instance, so a project
   that uses no parameters costs nothing more to open, analyse or save; it gets an instance when its macro gains a
   parameter.
8. **Stable keys.** Every child of a macro and every connection point has a key local to the macro (`slot path`, point
   designation), not a list index. A change of value keeps the tags, wires and hand edits of the children that still
   exist; this is the unique macro ID per object that E-12-053 asks for.
9. **Removed connection points are refused.** A change that would remove a point with a wire is rejected, and the
   message names the wire. This is deliberate for the first version: losing wires without a word is worse than one more
   step. A command that disconnects the listed wires and continues may come later; undo remains the safety net.
10. **Presets** are saved parameter values with a name ("Socket outlet, double, USB"). The Insert center shows presets;
   Properties shows parameters as ordinary fields with a live preview.
11. **Shared machinery.** Macros, symbols, parts and the other library kinds share one item model: hidden ID and key,
    version and update with a diff, parameters or inputs, and conditions in the format language. They differ only in
    role: compose, draw, order.
12. **EPLAN import** maps symbol libraries onto symbols, window, symbol and page macros onto macros, variants A to Z onto a
    choice list, value sets onto the combinations table and placeholder bindings onto parameter bindings. Export to
    EPLAN picks the file type by content (`.ema`, `.ems`, `.emp`) and expands the macro: each allowed combination
    becomes a variant, drawn with the symbols resolved for its values, since EPLAN symbols carry no conditions. A macro
    with more than 26 combinations, or with free values (numbers, texts), exports its presets only and warns.
13. **Project options are out of scope.** The other half of AG-05, how the content of a switched-off option is kept,
    stays open in [D-AG05](../roadmap/decisions.md#d-ag05); this ADR neither depends on nor decides it.

14. **Changes, not only conditions.** Besides showing or hiding an element, a value may draw an element of the symbol
    changed: moved, turned, sized or with another line style, relative to the element, so a later change of the base
    drawing carries over. Changes address elements by their key (point 8). When several values change the same element,
    the order of the parameters in the macro decides, the later one drawn over the earlier; the macro editor sets the
    order by dragging.
15. **What a value brings.** A choice value or a yes/no parameter may carry accessory parts (added to the device's
    parts, not replacing its part), property values (IP rating) and a short mark drawn beside the symbol (`IP44`), and
    may be limited to some values of another parameter (a feature offered only for some variants). These are bindings and rules
    of point 3 and 4 with a fixed, simple form that the macro editor shows as fields, so a residential macro needs no
    expressions.
16. **Values follow a chain.** A property of a placed device resolves from the base macro, the macro, the chosen value
    of each choice parameter, each yes/no parameter that is on (in their order), and the device itself, each
    overriding the one before. This is the default; a binding is only needed for anything else. Inheritance of
    properties is strict: a property of the base macro exists in every macro, value and device below it and shows
    whether its value is the generic one, inherited or overridden; it can be overridden there, never removed.
17. **Series and order numbers.** A macro may name manufacturer series (manufacturer, name, an order number pattern over
    its parameters, e.g. `0188{outlets:1=03,2=10}{usb?=U}`). The series is a choice parameter of the device, and its
    part is the part whose number the pattern gives; the combinations table is only needed where no pattern fits.
    The project chooses a series per macro, a device may choose another; the bill of materials lists the resulting
    parts.
18. **Mounting type** (flush, surface, built-in) is a standard choice parameter of installation devices; it selects the
    part, the 3D model and the default mounting height. With mounting type and protection degree as parameters, a
    device such as an outdoor socket outlet (surface, hinged lid, IP55) is a preset of the socket outlet macro, not a
    macro of its own.
19. **Names in the user interface.** A placed thing is a *macro*. Its yes/no parameters are shown as *features*
    (German *Ausstattung*), since *option* already names the project options of AG-05; a choice parameter keeps its
    own name (*Variant*, *Series*, *Mounting*).
20. **Drawing by value, not by formula.** The symbol editor shows a layer for each value of a choice parameter and for
    each yes/no parameter, so the author draws what a value adds or changes and sees it at once; a layer may build on
    another (a triple outlet on the single one). The editor writes the conditions of point 5 from the layers; authors
    who prefer it may edit the expressions directly. A preview of every allowed combination shows the result.
21. **3D by parameters, with a mounting reference.** The 3D model is a representation type like the others: its parts
    (frame, insert, lid, an extra position) carry conditions too, so the model follows the values. As in 2D, a value
    may add a body, cut one away or keep only the intersection (union, difference, intersection) of the bodies of the
    variant. All of this is data of the macro, edited in a small 3D editor of the macro editor, never code written
    for one device. Each mounting type
    gives the model a reference to place its origin on: a top hat rail for rail devices, the box and wall surface for
    flush mounting, the wall for surface mounting. The macro editor shows that reference in its 3D preview, and the 3D
    layout places the device by it.
22. **Where a macro lives.** A macro is built in, in the user's library or only in a project, and the editor always
    shows which. A copy can be taken from a project into the library and back. When a built-in macro is newer than the
    user's copy of it, an unchanged copy follows it, a changed one keeps the user's version and offers the update with
    the diff of point 11.

## Consequences

- Positive: one concept to place, learn, document, import, check and report, from one device to a whole plant. No limit
  on variants. Every macro, from one device to a plant typical, uses one editor.
- Positive: symbol conditions are small and also serve multi-pole contacts and optional PE pins everywhere.
- Negative: live re-resolution needs the format language (2.7) and the operations (2.3) first. Until then, features on
  master keep today's model and migrate later.
- Negative: rules can grow complex. Rules are declarative expressions only, with no scripts and no side effects.
- Negative: export to EPLAN is lossy for large macros; more than 26 combinations or free values leave only the presets.
- Rules out: a separate kind for one trade (such as device families), a separate macro-parameter model, separate window, symbol and page macro
  types, symbols as classes, and a fixed number of variants.

## Alternatives considered

- **A. EPLAN's model as it is** (variants A to Z, placeholders, value sets): proven and imports directly, but limited,
  without rules, and options that only change a drawing need extra variants.
- **B. Device families as their own library kind** beside classes (the first shape in [#277](https://github.com/nilres/OpenECraft/issues/277)): quick for residential work, but a
  second parameter mechanism next to ADR 0010.
- **C. One kind for everything, symbols included:** simple on paper, but it ties one drawing to one meaning, makes a
  change of standard touch logic and breaks the one-to-one import of EPLAN symbol libraries.
- **D. A new name** ("blueprint" is the best unused word): a clean break from EPLAN, but every command, text, document
  and the 20 languages would change, and EPLAN users would learn a new word for an idea they know.

## Implementation order

| Step | Needs |
| --- | --- |
| Agree this ADR with the maintainer and [#277](https://github.com/nilres/OpenECraft/issues/277) | – |
| Add `component_class` (shown as macro) to the library kinds of 3.4 | 3.4 |
| Symbol inputs and element conditions, drawn as layers per value (point 20) ([2.48](../roadmap/phase-2-object-model.md#2-48)) | 2.7, 3.4 |
| Macros with parameters, bindings, combinations and presets, single inheritance (`extends`, a base macro shares symbols, parameters and values), changes, accessories, value chains, series, mounting references and the place of a macro (points 14 to 22); placing makes an instance ([2.49](../roadmap/phase-2-object-model.md#2-49)) | 2.3, 2.7, 2.48, 3.4 |
| Re-resolve on value change, stable keys, refused point removal | the step before |
| Insert center presets, bare symbols as smallest macros, parameter fields in Properties | the step before |
| EPLAN macro import onto classes; migrate today's macros and the macros of [#277](https://github.com/nilres/OpenECraft/issues/277) | the step before |
| Abstract classes, interfaces, slots and generation of pages (rest of ADR 0010, [2.24](../roadmap/phase-2-object-model.md#2-24)) | the step before |

## Links

- [ADR 0010](0010-configuration-layer.md), [configuration.md](../architecture/configuration.md),
  [coverage.md AG-05](../architecture/coverage.md#ag-05-options-variants-macros-with-value-sets-and-placeholders-adr)
- [domain-model.md connection points](../architecture/domain-model.md#connection-points),
  [ADR 0002](0002-operations-write-path.md), [ADR 0007](0007-format-language.md)
- [#277](https://github.com/nilres/OpenECraft/issues/277) (residential installations); roadmap items [2.48](../roadmap/phase-2-object-model.md#2-48) and [2.49](../roadmap/phase-2-object-model.md#2-49)
