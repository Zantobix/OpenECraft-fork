- **Device families**: a socket outlet, switch, breaker or other device with its
  variants (the forms, each a part of its own), options (marks, accessories, values,
  available for some variants) and drawings (schematic and installation plan symbol
  with a layer per variant and option, the 3D model of each variant); families build
  on base families, carry product series and property values, and the devices placed
  from them change variant and options in their properties, in the schematic as in the
  building. Built-in families for the generic installation parts, breakers, fuses and
  residual current devices; commands `list_device_families`, `device_family`,
  `define_device_family`, `remove_device_family`, `set_device_variant`,
  `set_product_series` ([docs](docs/features/symbols.md#device-families)). A family's
  variant and options are its parameters, typed (the variant and each option group a
  choice, any other option yes or no): `device_family` lists them, `set_device_variant`
  sets a device by them (`values`).
  The socket outlet type F takes a hinged lid, a USB charger and surge protection (one
  position more) on every variant, in the plan and in 3D, with their parts in the
  catalog, and in the symbol editor as layers of its drawings. Base families are not
  placed: the Insert center hides them and the symbol editor lists them under *Base
  families*; a new family starts empty, as a copy or built on another, and deleting one
  asks first (a built-in one is only reset). A changed built-in family keeps its place
  in the lists; when the built-in one is newer than the user's version, the symbol
  editor offers to take it over or keep the user's.
  Socket outlets have a number of outlets (1 to 4; from two the plan symbol has a
  stroke and the number), are flush- or surface-mounted (*Mounting style*, always one)
  and have no degree of protection, IP44 or IP55, each with a hinged lid (*Degree of
  protection*; a hinged lid alone of earlier projects is read as IP44); type E
  (FR/BE) with its earth pin stands beside type F. Presets of a family (named
  combinations of a variant and options, such as the outdoor socket outlet: surface-
  mounted, hinged lid, IP55) are listed in the Insert center under their family and
  offered in the device properties; devices of the former outdoor family are read as
  type F with them. Each family has a main page in the symbol editor (name, base family,
  suggested texts, presets, values, product series, products); users make their own
  base families; a device can take another product series than the project's.
  The symbol editor and the Insert center show where a family comes from (built
  in, the user's library, the project); the 3D view of the symbol editor shows what the
  part is mounted on (mounting rail TS35 as in the panel layout, or the wall) and the
  origin of its model. The product overview of a family is written in the normal size.
- **Parameters of device families**: a number, choices and yes/no options, the
  product series last, listed in the Insert center and the properties as a scrollable
  list and in the context menu as a submenu each; in the symbol editor the options of
  a parameter are a folder of layers (dragged only inside it, *Exclude each other*
  switched off for options that combine), layers repeat once per number or grow with
  it, texts take the values of the device (`{count}`). The 3D models of families are
  bodies as data (boxes, cylinders, outlines with conditions, repetition and growth
  with the number), edited in the 3D view of the symbol editor; the socket outlets are
  built from them. The symbol editor opens on its *Library* page with all families as
  a tree, shows the path *Library › … › family*, switches between *Overview*, *2D* and
  *3D*, and shows the tabs *Draw* and *3D* of its ribbon only in their view. The
  family of a part is found without numbering its combinations each frame: placing
  no longer lags. The tab *3D* holds the tools of the bodies (new box, cylinder or
  extrusion, delete, duplicate, order, how the chosen body is joined and repeated);
  cutting away and keeping the common part are exact for every shape (convex solids:
  a cylinder is cut as the prism of 24 sides it is drawn as), not only box by box. The
  names of the built-in bodies are translated. The Insert center shows the parameters
  of a family under its name (*Number of outlets 1–4 · Degree of protection · …*). New
  family, symbol, copy of a built-in symbol, symbol from an image and delete are on the
  start page beside the library tree, no longer in the ribbon.
  The pane *Parameters* shows every parameter as a folder: a number with its smallest,
  largest and default value and the offset of each further piece in 2D and 3D (its
  variants are made from it, no longer stored one by one; stored ones of an earlier
  library become the number), a choice of *exactly one* (radio buttons, the default
  cannot be taken away) or *at most one* (none or one) with its default shown grey
  beside the folder's name, and yes/no values; *New parameter* adds each kind, values
  are added, renamed and deleted in their folder, two values of a choice can no longer
  be ticked together. The pane *Structure* at the left lists the bodies of the 3D model
  grouped by their condition with their properties below, or the elements of a drawing;
  a click on a body in the 3D view chooses it there and marks it orange. The overview of
  a family sets what its devices are mounted on (wall, ceiling, floor, ground outdoors,
  mounting rail, mounting plate) and the zero point of its model, which the 3D view also
  picks by a click; it lists the families built on it as links. The 3D view has a view
  cube, the number field arrows and a slower drag, the pictures of the cards show the
  values chosen and a click on a 3D picture shows it at once; a new device takes the
  defaults of the parameters.
- **Symbol editor for families and symbols**: the user's library in a window of its
  own with a ribbon, the panes *Parameters* and *Settings* at the right and *Structure*
  at the left as tabs like the panes of the main window, variants and options reordered by dragging, drawing tools
  like a drawing program (selection frame, direct selection of points, curves, ellipse,
  texts), undo back to the last save. The library is kept as one readable JSON file
  per family and per symbol (`library/families/<key>.json`, `library/symbols/<key>.json`
  with an `index.json` in the app's store); a library of an earlier version is taken
  over at the first start. The drawn elements of a symbol have names (`e1`, `e2`, …):
  what an option hides or changes refers to them by name, so it stays with its element
  when elements are reordered or deleted, and a connection point keeps its designation
  by its name.
- **One Insert center for the schematic and the building**: in a room it places the
  device families and the outlets, switches, lights, heating parts and boxes on the
  walls; *Insert › Outlets, switches, heating* opens it. A device family being placed
  shows the 3D model of its part, its variant and options to choose before the click,
- **Symbol editor: one place per task**: the pane *Structure* at the left lists the
  bodies or the elements of a drawing grouped by when they are drawn, and below it the
  pane *Properties*, a docked tab of its own, shows the settings of what is chosen (the
  pane *Settings* at the right is gone); an element gets its condition there (always, from a number of
  pieces on, with a value). *Parameters* holds only the parameters: folders closed at
  first, with the 3D model, plan and schematic symbol of their default; the default of
  a choice is its bottom value (or none), *Delete parameter* deletes a parameter and a
  right click on a value *Delete value*; the number has its offset per drawing and the
  menu *Layers per piece*. *Pieces shown* and *Always show number layers* above the
  view; three previews, each by itself or all at once (*All previews*): *Without
  derived colour* (derived parts are drawn blue otherwise), *Mark repeated* (the copies
  per piece in violet), *Fill in variables* (`{count}`); a *Preview window* turned on
  its own or with the view; *Pieces side by side* instead of a step of the 3D model.
  The 2D drawing zooms in up to 400 pixels per millimetre, the tab of the drawings is
  named *2D* as its view, the head of a parameter is grey like its values, the values
  move only inside their parameter, and a choice is not turned into values each yes
  or no. In 3D the places of the bodies count from the
  zero point (axes drawn over the model), a chosen body is moved by dragging its
  arrows with snapping, *Pick zero point* snaps to corners and middles of edges and
  faces, sizes are never below zero, a step may be the body's own width, height or
  depth, conditions and numbers are checked while typed (menu *+*) and type E shows its earth pin. The arrows of number fields no
  longer go back and forth at the end of their range.
- Device family editor (review R36): the editor shows what is edited – the elements of
  the layer or value chosen, variables as written, no copies, no colours – and
  *Result in the editor* (ribbon Start › View) shows the result there too; the
  *Preview* shows the result with icons for *Colour inheritance* (named as what it does),
  *Mark repeated* and *Fill in variables* and the number of pieces shown, floats or docks
  at the left or right, and its view cube has a strip of its own; the preview buttons
  above the view are gone (ribbon only), *All previews* sets back what was on before;
  a whole parameter moves by arrows or by dragging, the pictures of the cards line up;
  in 3D a click only chooses a body, its arrows come with the tool *Move* (M), and the
  wall is seen through while its flush box is chosen; the stroke with the number of the
  built-in socket outlets is a layer of its own, not repeated per piece.
- Device family editor (review R37): the drawing area edits and the preview shows the
  result. The drawing area shows what is edited in colour and the rest of the base
  configuration in grey, not to be chosen (*Show context*), and in 3D the wall or the
  mounting rail, always seen through (*Show mounting*; ribbon Start › *Drawing area*,
  beside the group *Tool* with *Select*, *Move* and *Pick zero point*); *Result in the
  editor*, *All previews* and *Always show number layers* are gone. The preview shows
  the base configuration with the value edited, its 3D model in the upper half and both
  drawings side by side below, shrinking with its pane; its icons switch its colours,
  the filled in variables, the mounting and turning with the view, its *Pieces* change
  only the preview, its legend shows only while a colour is on, its small view cube
  is clicked like the large one, and it floats, docks and closes by the menu of its tab
  alone, without a title bar of its own. Every pane has its own menu button. The
  pictures of the cards show the base configuration with only their value, a click on
  a card edits it; *Properties* shows the element chosen, else the layer edited with
  its drawings; the settings of the symbols of a family are in its overview. The flush
  box and the surface box are bodies of the device like any other (*Part of the
  mounting* is gone, older files still open): the zero point alone sets where the
  device lies in the wall.
- Device family editor (review R38): what is taken over, what the value edited changes
  and what is repeated per piece are marked by patterns no colour of a body can be
  taken for (grey and yellow striped, hatched grey and violet, grey and turquoise
  striped across), alike in the pictures of the cards, the preview and the drawing
  area, in 2D and in 3D, so that the edges of the context are seen; what the value
  changes can be chosen. The colour a value gives a body (grey with IP55) is set with
  the value in the properties of the body. The zero point is shown, hidden by the
  bodies, only while *Pick zero point* is on, with a small menu to type it; the view
  cubes name their axes in red, green and blue; the 3D view pans with the middle mouse
  button and zooms at the pointer, the model fills it. The preview gives two thirds of
  its height to the 3D model and links to the view by a lock. Parameter cards are
  dragged by a grip and keep their settings in the menu of a right click; the kind and
  default of a parameter are wrapped under its name; fields name their axes x, y, z;
  names of connection points are in the colour of text; a choice in the drawing or the
  model is shown in the list of *Structure*. A base family that is not placed says what
  it hands on instead of empty pictures. Dragging the line of the right panel no longer
  moves the left one, and the pictures no longer flicker when the view changes.
- Device families, review R39: everything a family of the symbol editor has is made by
  commands too (plugin `device_families`: new family, settings, parameters and values,
  drawings, 3D bodies, connections). A body taken over is changed while a value is
  chosen (size, place, colour as a change by the value, listed and taken back with the
  body); a copy whose bodies were all deleted keeps none. Every mark has the same
  diagonal pattern in its own colour, the legend names only the marks shown, on the
  drawing area too; drawing area and preview mark by one rule; card pictures have no
  patterns. Families have one list of connections with points on the 3D model and may
  be mounted on several (a luminaire on the ceiling or the wall).
- Symbol editor: the preview shows any combination of values, chosen in its menu
  *Values* (all values at once, a choice as a choice, at most one with none, yes/no
  ticked), its 3D model and both drawings alike.
- Installation plan symbols lie on the wall at their zero point; the dashed lines of
  the plan end at their first connection point. Older drawings stand 4 mm from the wall
  as before until their zero point is moved onto it (overview of the family,
  `draw_family` with `zero`); the plan drawings made for the built-in families have it
  there already. The drawing area shows the wall.
- Symbol editor: the context of the drawing area shows the layers of the number with
  `{count}`; points of connections are given from the zero point like the places of
  the bodies; a family with a number edits its base configuration in 3D; the hints
  name the marks of the legend.
- The connections of the built-in socket outlets have their points on the 3D model;
  the CEE socket outlet has L1, L2, L3, N and PE. A family's own list of connections
  is all of them (a connection removed stays removed).
- Symbol editor: the point of a connection is clicked on the 3D model; a double click
  on a hatched element of the drawing area changes it in the value edited.
- `device_family` also answers with the family's own fields (`own`: bodies,
  connections, constants, mounting, zero point, number, presets, values with groups and
  properties), so that a family can be read and rebuilt field by field.
- Symbol editor (review 41): only Del deletes, not the backspace key; a copy whose
  bodies are all deleted has an empty model (no part model in its place); the
  configuration under the preview is no longer cut off; the wall around a small model
  is small; the arrows of the Move tool sit on the middle of the body and the view
  follows while dragging; a body made while a value is edited belongs to that value
  alone; a parameter is deleted by the menu of a right click on its head.
- Symbol editor: every setting of a body can depend on values (*Changed by values*:
  colour, place and size, each under its condition, added with *Add a change by a
  value*); a body taken over shows all its settings; *Repeat* has *After the pieces*.
- Connections: the page of the family sets only their number, names and conditions;
  each gets its point by itself in the schematic symbol and on the 3D model, listed in
  *Structure*, chosen in the list or by a click on its ring in 3D and moved by its
  arrows, never deleted. The connection point tool is gone for families; older files
  keep their points. `set_family_connection` keeps the point when `at` is not given and
  renames (`rename`); `set_family_element` puts an element of a drawing under a
  condition, hides or moves it with a value or moves a connection point.
- Symbol editor: *Show mounting* also shows the wall of the plan drawing; a click on
  `{count}` in the context edits its layer; text fields offer the variables (`{count}`,
  the parameters) in a menu; what is taken over is marked as taken over also when it
  is repeated per piece.
- The flush box of the built-in socket outlets is repeated for the surge protection
  module too (`count+spd`), as its frame grows.
- Symbol editor, found when rebuilding a socket outlet with the mouse alone: the group
  of a value is taken over when its field is left (typing a name no longer makes a
  parameter of every prefix); the menu of the variables beside a text is no longer
  pushed out of the pane; the connection points placed by themselves stay on the front
  of a small model; the hints of the 3D view without bodies name the buttons that add
  one.
- Command line / MCP: `set_family_value` also changes the key, the choice, the place of
  a value and of its parameter, whether it changes the drawing and the variants it is
  available for; the new command `set_family_variant` renames, moves and bases a
  variant – the fields of the pane Parameters the commands lacked. Renaming a value
  now also renames it in the conditions and numbers of the bodies, their changes, the
  connections, the presets and the defaults (in the editor too), so that a body no
  longer loses the value it depends on.
- Symbol editor: the text box of a text no longer covers the row below it (*Position*)
  beside the menu of the variables.
- Symbol editor: a body repeated once more for a value (the flush box of the socket
  outlet, repeated `count+spd` times) is no longer hatched as changed by that value; it
  is marked as taken over like the other bodies the value leaves alone.
- Symbol editor: a connection point chosen on the 3D model is dragged itself over the
  faces of the model, snapping to their corners and middles, as in the 2D drawings; its
  arrows still move it along one axis and its place can be typed.
- Symbol editor, levels and conditions (concept v2): the levels *Basic*, *Advanced* and
  *Expert* at the top right of the ribbon; a violet bar and frame say which layer is
  edited (*Layer: IP55 · New things and changes apply only with IP55*); the stripes of
  the marks are gone: other layers grey and pale, what the value changes green, further
  pieces grey and dashed. The number of pieces from–to is a property of the family at
  the top of *Parameters* (`set_family_pieces`), no longer a kind of parameter; bodies
  and elements repeat *Once*, *Per piece*, *Grows with* or *After the pieces* in their
  properties (the ribbon no longer has *Join* and *Repeat*), which are ordered by what
  depends on what. Conditions on elements of a drawing (`set_family_element` with
  `when`, `repeat`, `offset`, `group`), groups with a condition (`set_family_group`), a
  zero point per value (`set_family_zero`); connections have a potential, direction,
  voltage and cross section, inherited field by field from the base family, and on a
  mounting rail their inputs lie at the top and their outputs at the bottom. The tools
  *Select*, *Move*, *Zero point* and *Connection* (keys V, M, O, C shown as small
  badges) are at the same place in the tabs *2D* and *3D*; a connection is a red ring
  with its name in 3D as in 2D; the 3D view is perspective or orthographic and keeps
  its place while the values change.
- Symbol editor, groups and inheritance: an element repeated per piece without a
  condition stays in the base form in 2D as a body does in 3D (no layer of its own, no
  change of mode); groups are made with the mouse (*New group* above the bodies and as
  the layer of an element; renamed, given a condition or deleted by a right click), the
  list of bodies has a search and filters, the family page an *Overview of the
  conditions* and, for a family built on another, *What this family does differently
  from its base* with an arrow back for each; the tool *Zero point* sets the zero point
  of the value edited; *Visible when* of an element offers the values by name; the
  number of pieces has no folder of its own any more (its default is set beside
  from–to) and is named in the language shown; the 3D legend lies in the view; German
  texts are impersonal (checked by a test).
- Symbol editor help: a topic with a picture for each part of the editor (families, levels,
  base form and values, pieces, conditions, groups, inheritance, zero point,
  connections, keys, saving), opened at its topic by the *?* of the panes.
- The drawings of the built-in device families are drawings of the symbol editor, drawn
  again element by element with its operations: devices of built-in families are drawn
  with them and editing a family starts from them (the installation switch keeps its
  seven variants); a variant symbol chosen in a family of the project still wins.
- Symbol editor: the tool *Zero point* sets the zero point of the value edited in the
  drawings too (surface-mounted another than flush; *Reset* takes it back; MCP
  `draw_family` `layer_zero`); *Visible when* in Expert shows the values by their names
  (*Keys* for the text); *Pieces side by side* is beside the number of pieces again; a
  group is one for the 3D model and both drawings (made, renamed, given a condition in
  one, so in the others).
- **Symbol editor dialogs, messages and checks**: *New* asks the name of a family and
  what it builds on (*New in the library*), *New parameter* asks kind, name, values and
  default at once; a short message with *Undo* follows putting an element on another
  layer and deleting or moving a value, variant, parameter or family; a card explains
  layers, pieces and conditions the first time; the check `device_families` reports
  conditions that name no value or never hold, values without effect and choices
  without default, listed in the symbol editor too; the wall behind a family for wall
  and ceiling follows the variant shown; the preview fills in `{count}`.
- **Symbol editor, Advanced and Expert**: Expert has no layers at the right, a condition
  is set in *Visible when* and with *with …* beside colour, place and size; the base
  form is the lowest card everywhere, *Applies in* and the eye are gone; a click on a
  grey element while a value is edited changes it in that value (*Remove the change*,
  *Hide with …*), *Del* and the menu hide an element of the base form with the value
  (message with *Undo*); *Structure* marks what a value changes or hides; the 3D view
  has the menu of a body; the menus of the drawing area name the element and share
  their buttons; a body that cuts away is drawn transparent with dashed edges; the
  overview of the conditions says what a value changes; hints for a condition never
  true (*Either of them*) and for a value without effect; the size of a piece comes from the
  base form only.
- **Family symbol editor, preview shows the result only:** the preview draws the value
  edited only where the values shown draw it, and the rules of the elements hide and change
  there what they hide and change (two degrees of protection no longer lie on top of each
  other).
- **Family symbol editor, one field for each kind of value:** rows of fields have one
  height, a choice of several values is a list (the vertical alignment of a text no
  longer lies over the row *Rotation*), numbers are shown as the language writes them
  and typed with a comma or a point, a number of pieces is a whole number; down from
  Expert the level changes without a dialog when nothing is restricted below. The
  values of a device name every parameter, so a condition on a value not chosen no
  longer holds. Commands `family_properties` and `set_family_property` read and set
  every property of an element (always, in the layer of a value, under a condition).
- Device families: a device remembers the value of each parameter of its family; the
  parameters and bodies of a family keep their keys once made, also in a copy made in
  another language. Commands `family_elements`, `add_family_element`,
  `remove_family_element`, `move_family_element`, `group_family_elements`,
  `set_family_parameter` and `family_problems` work on the elements and parameters of a
  family.
- Device families: the condition of a body and what a value changes of it are stored as
  rules at every level; Advanced shows them as the layers of the values and writes what is
  changed in the layer of a value as a rule, and switching the level no longer converts the
  bodies. The same holds for the condition
  of a connection, its place with a value and the zero point of a value; the place of a
  connection is set in the layer of a value as a rule in the connection window.
- Device families: the built-in families are shipped with their conditions and changes by
  a value as rules. A value a device does not have reads as no in a rule as it did in the
  older form, a rule with a condition wins over the rule without one wherever both hold,
  and `family_problems` reads a colour or a text as what it is instead of an expression.
- Device families: the body window draws name, join, how many times and the other rows of
  the description with one column of labels at every level; the join is offered from
  Advanced, "how many times" sets the formula of the way the body follows the number of
  pieces (also when it grows or comes after the pieces), and a body set to cut away cuts
  all bodies before it until told otherwise, also when set by a command.
- Symbol editor: the rows of the body window share one column of labels, at its left as in
  the other lists of properties; the marks of what a value changes, the notes and the list
  of the changes stand in the column of the fields. A value taken over names its built-in
  family in the language shown, and Advanced lists as locked rules only those its layers
  cannot show.
- Symbol editor: the window of Expert draws its settings as rows of the same field set as
  Basic and Advanced: the same column of labels, the names of the description (Position,
  x / y / z), numbers as the language writes them, lists of one width, and a field that does
  not fit beside its label and the button "when" goes under them. The step of a body is one
  vector field with the menu of each axis (width, height, depth, one piece) at every level,
  and setting how a body repeats gives it the step its copies need wherever it is set
  (Advanced, Expert, the command line).
- Symbol editor: the electrical settings of a connection are rows of the description at
  every level: the potential a list (free, L, L1–L3, N, PE, control circuit, data), the
  voltage only for a live potential, cross section and terminals not for data. Each field
  says where its value comes from, field by field from the base family, and one set here has
  the button back to the base family's value (`back_to_base`). The steps of a connection
  repeated per piece are vector fields, and a number not set yet shows the least it may be.
- The head of an element of a drawing and of a connection point in the symbol editor (label,
  position, size, rotation, text size, alignment, line, fill, colour) is rows of the field set
  named as the description of the families names them – „Position (mm)“ with a number per
  axis instead of loose fields. The place of a connection for any condition (two values, a
  comparison) and the zero point at every level go through the same rows, and the command
  line takes the potentials and directions of a connection from the same description.
- A row of the field set puts its field under the label where the label is longer than its
  column or the field (a place, a list) does not fit beside it, so that no label is cut and no
  field runs beyond the pane. In Expert a plain number of a setting the description has as a
  number (voltage, cross-section, terminals) is its number field as at the other levels, and
  the repetition and condition of an element of a drawing are rows of the description too.
- The rule window and the conditions of Expert read a property the device family takes from
  another family (such as IP55 compared with 0) by its name and the name of its value in the
  language of the editor, as for the family's own properties.
- A setting with a usual value (the line width of symbol lines) shows it in its own field as
  "standard" and goes back to it when the field is emptied, instead of a separate "Default
  width" box; the changes an option makes to an element, the moved zero point, the steps per
  number and the constants of a device family use the same number and vector fields with the
  pair of arrows, and the table of connections takes its potentials, directions and when a
  voltage or cross-section is shown from the description of the families.
- The position, rotation, size of text, alignment, line and fill of an element of a drawing are
  values of the device family like those of a body: the same rows for every kind of element
  (a circle has "Position" for its centre), set through the command line too, and the line type
  offers dotted and dash-dot lines in every window. The point of the installation plan symbol
  is shown as the line stub with the rows of its description, and in Expert a connection point
  of a drawing shows its label and position once.
- The structure of the device family editor lists the stack top first in 2D and in 3D (what
  lies over the others first, the base form at the bottom), so that a body that cuts away
  cuts what is listed under it and "Move up" moves its row up; its sections and groups fold
  away by their head in both views, the 2D list has the button New group too, and an element
  chosen in the list is brought into view on the drawing area.
- The structure of the device family editor draws one kind of row in 2D and in 3D (picture,
  name, marks, number of rules, chain, grip), has the search and the filters above it in
  both views, names the bottom section "Base form" in both and lets the connections and the
  zero point fold away too. A group is a block of the stack: it is moved up and down by its
  menu or dragged by its grip, a body goes past a whole group and leaves its own at its edge,
  and a body or element dragged onto another lands over it (in 2D: on another layer);
  families of older test versions are opened with the bodies of each group together where
  their 3D model stays the same. In Expert the label and the position shown at the head of a
  connection point keep their button "when".
- The device family editor has one frame for all its windows: closing one with entries not yet
  taken asks "Apply", "Discard" or "Keep editing" (Enter and Esc work as in the other
  windows), and a message names what happened and offers "Undo". *Parameters* has the list
  "Shown values" with a search field (what the drawing area and the preview show, nothing in
  the family changes) and "Further views" lists only the views not shown yet. The tab
  "Problems" and hints on the drawing area name what keeps a family from being defined and
  what is only a hint; `family_problems` lists them on the command line and for MCP. A
  "Step (mm)", the grid and the arrow keys (Shift: ten steps) move what is chosen in 2D and in
  3D alike, and the zero point is marked the same in both. The rules of level Expert, the
  "Overview of the rules", "Make rules of the layers" and the line stub as the target of a
  rule are described in the documentation (`set_family_rule`, `family_rules`,
  `check_family_expression`, `set_family_level`).
- Symbol editor, repeating: the step of a connection is a number or a name such as `piece`, as
  the step of a body, at every level that shows it; "How many times" offers `count` and
  `count-1`, a label or a text the number of the copy `{n}`; a connection no longer offers
  "Grows with". Menus are as wide as their longest entry, groups and the sections of a
  condition move up and down alike, the structure opens or folds all groups at once, a body
  that is the same with every value is deleted without asking to hide it, and a new body sits
  in the middle of the face seen.
- Symbol editor, 3D drawing area: the further pieces of a body repeated are drawn pale and a
  click on one chooses the body; a click meets what is seen, also where a body of another
  value cuts the body (the drawing and the click share one list of bodies).
- Commands `make_family_rules`, `leave_out_family_drawing` and `take_builtin_family`: what the
  symbol editor does with "Make rules of the layers", leaving out a drawing or the 3D model and
  taking back the built-in family is a command too; `set_family_connection` takes a step by a
  name (`piece,0,0`).
- Symbol editor: a formula shown read only below its level has a link to the level that
  edits it ("Edit in Advanced", "Edit in Expert").
- Symbol editor: everything of the old symbol editor is in the family editor: "Open in new
  window" (and back into the main window), "Place in schematic", "Placed {}× in the project"
  beside Delete in the library, import of EMA and KiCad symbols into the library, symbols of the
  project edited and saved back into it, and undo of the library by the operation engine with
  every step named after its command.
- Symbol editor: the problems of a family have a button to the place where they are mended;
  a drawing shows its hints too (nothing drawn yet, what keeps it from being placed); the
  further pieces of what is repeated per piece are shown grey in 2D as in 3D.
- Symbol editor: the overview lists the properties of the family in the one form of a row; the
  step of an element repeated per piece in a drawing takes the name `piece` as that of a body,
  and the switch "Pieces side by side" is gone; texts, labels of connection points, steps and
  Expert offer the same names.
- Symbol editor: *Bring to front* (Ctrl+Home) and *Send to back* (Ctrl+End) put an element
  or body at the very top or bottom of the stack, *Move up* and *Move down* move it by one
  place, in 2D, 3D and the command line alike. A statement of a connection such as the
  number of conductors keeps what was entered ("2,5" stays 2.5), also through `values`.
- Symbol editor (review R56): a row of the structure dropped in the lower half of another comes
  under it, also under the last one, and the whole head of a section takes a drop; a new body
  comes into the group of the one chosen, over it. A click in 3D meets the face that is drawn,
  also through cuts; in 2D the shape on top. Windows keep their place and size and scroll; the
  help has a search and lists every key. Vector fields wrap in narrow panes, names are offered
  below a field while it is edited instead of a small menu button, the step of a connection
  says whether it holds on the 3D model or in the drawings, the 3D grid lies behind the model,
  pale further pieces keep their outline, and the mouse hint is no longer cut off in a small
  window.
- Symbol editor (review R56.13): the built-in device families are made anew with the commands
  of the plugin alone, as a person draws them – few named bodies in groups, round sizes, the
  type E socket outlet built on the type F one, a 3D model for every family. `add_family_variant`
  adds a variant with its key and part, `set_family_variant` sets the part, `set_family_preset`
  takes the key of the preset, `draw_family` draws an arc through three points; a parameter made
  with a name takes its key from the name. The step of a connection in a drawing takes `piece`
  as in 3D, and the help lists every variable.
- Symbol editor: its ribbon folds groups that do not fit into a button each, as the main
  ribbon does. Deleting an element in 2D never asks; the changes of it in other values go with
  it, said in a message with Undo. The built-in switch, luminaire, connection box and rail
  devices have connections on their 3D model, the breaker its auxiliary switch. The rules of
  the built-in families hold in every language, the variant is one of the values shown, and
  the step of a connection in a drawing no longer offers the rules of the 3D model.
- Device families: a connection renamed in a copy or a family built on another keeps its place
  and its electrical values, Duplicate takes every drawing the family is shown with, and the
  earthing clips and the CEE schematic of the built-in families are drawn right. Every field of
  Expert that takes a name offers the names below it, a name can be typed into a number field
  (`piece` into the step), and the rule window lists the variables of the help. The line of a
  drag in the structure is drawn only where letting go does something; the arc tool draws an
  exact arc of any sweep.
- Device families: windows of the symbol editor open in the middle of the screen and their
  content grows with the window. The pale copies of what is repeated have a lighter contour.
  The step of a connection has two named rows at every level, on the 3D model and in the
  drawings. A field with names has a strip below it that opens their list. The text of a
  condition shows names and values in the language of the interface. The lines of the socket
  outlet schematics end above the arc, Fit takes in the whole drawing, and bodies taken over
  from the base family can be dragged in the structure.
- Device families: the step of a connection is shown as it is computed, the step of the bodies
  repeated per piece. The drawing area draws the further pieces of a drawing repeated per piece
  pale, as the 3D view and the legend do, names the first piece as the 3D model does, and Fit
  uses the real size of the drawing area. A renamed connection with a value of its own can go
  back to the value of the base family. The buttons of the symbol editor's ribbon keep their
  place (buttons that do not apply are greyed), lists take the height of their window, formula
  fields show the names of the parameters in the language of the interface, and the label of a
  connection point, the condition with keys, the values of a connection and the order number
  pattern offer their names below the field.
- Device families: a built-in family changed or copied under another language than English
  keeps the names of its parameters and values as the built-in family has them and shows them
  translated, so its rules keep working (before, every rule over the degree of protection of a
  socket outlet changed in German read "never true"); copies saved that way by an earlier
  version are read so that their rules hold again. An edit on the layer of a drawing keeps the
  step of its connection points. A field of a connection taken over from the base family says so ("Taken over from
  …") also after another field was changed or taken back.
  Drawings take over from the base form and from a base family element by element as bodies do
  (review R59.1, R59.2): a new variant starts on the base form alone, also when the drawing is
  made first; an element taken over and deleted is hidden in that variant, value or derived
  family only, with Delete entirely, listed in the overview with an arrow that shows it again
  (`show_family_element`), and a change of one element makes only that one the family's own;
  drawings saved whole by an earlier version still load and take over from then on.
  Green marks whatever is changed against what is inherited, in 2D and 3D: what a value or a
  variant changes (also by a condition of a group or a rule, and in the base form what the
  values shown change, such as the frame growing with the number), and what a family built on
  another changed of its base, also marked in the structure; a value's card counts everything it
  adds, changes or hides. A click on an element taken over only chooses it in the variant or
  value edited (also in the structure); the first edit makes it a change. Deleting deletes only
  in the base form or what exists in the value or variant alone, else it hides with a message,
  on every way and at every level. The line over the drawing area names where elements are
  hidden (an option, a variant, this family).
  What a value or a variant takes over unchanged is blue again (*taken over*), as the legend
  says, with a switch of its own (*Mark inherited*); the legend and the drawing read one table,
  in 2D and 3D. A variant made in the editor gets a key that is no number (`variant1`), so that
  it is never taken for a number of pieces; a number typed as the key of a variant is refused.
  The Insert center shows the 3D model of a device family as it is now (the one the device
  placed gets), not the model its part had before the family was changed.
  The built-in families draw what all their variants share once, in the base form, with the
  connection points they all have (switch, luminaire, device connection box); a variant draws
  only what it adds and builds on another where it is that one with more (two-way on on/off);
  no line lies twice. Their variants are keyed with names (`16a`, `230v`), never with numbers.
  A card of the symbol editor shows no empty picture. The strip that opens the list of a field with names
  is as wide as the field and lies over its lower edge.
  What is chosen is magenta in 2D and 3D alike. Nothing of the symbol editor is written smaller
  than the standard text, the legend on the drawing area neither. The join of a body has one
  list of texts everywhere: Unite, Cut away, Keep the common part.
  Families of earlier versions are brought into today's form when a project or the library
  of families is opened: variants keyed with a number become `variant1`, `variant2` (the
  devices of the project keep their variant and their part; numbers of pieces stay numbers),
  every line, polyline and circle of their drawings is a curve with handles, as *Convert to
  curve* makes it, also in the built-in drawings, and bodies that used the setting *Cuts* are
  put in the order that cuts the same. The setting *Cuts* is gone: a body that cuts away takes
  from the bodies before it in the list, what lies after it stays whole (the lid of the CEE
  socket outlet is no longer cut).
- Symbol editor: a drawing a family makes from the symbols of its parts has curves too; the
  names of connection points stay in the colour of texts where their point is marked blue;
  a condition on a built-in value can be clicked in every language and is written back with
  the name the family stores; while the symbol editor is open the project behind it is shown
  as it is, not greyed, and takes no clicks; what is chosen in 2D is magenta as in 3D.
- **Symbol editor: switches at the drawing area:** the switches of the display (*Show
  context*, *Show mounting*, *Result*, *Display follows editing*, *Further views*) are small
  icons at the bottom right of the drawing area, in 2D and 3D alike, no longer in the ribbon;
  the colours are switched at their line of the legend. *Place without the rules* draws dashed
  where an element would be without the rules that move or size it. Coupled further views
  follow the direction of the 3D view, not its zoom. The line under the drawing area names
  the tool, what is edited and the next step; the mouse, the keys and the lasting
  explanations of the panes are in the help. Switching down from Expert shows as a picture
  what becomes layer cards again and what stays read only. An element has the same name in
  the structure, the properties and the menu; *Recently used* in the Insert center shows the
  pictures of the device families.
- **Symbol editor: one rule for the colours:** what belongs to the variant shown is drawn as
  it is, taken over or not; what the value edited changes is green; grey (dark faces, light
  edges) only the further pieces (dashed) and, with *Show the unseen pale*, what is hidden.
  The same on the drawing area in 2D and 3D, the pictures of the cards and the further views;
  *Mark changes* and *Mark repeated* switch the colours there too. Deleting a body taken over
  while a variant is edited hides it in that variant, as for a value.
- **Symbol editor: variants and views:** a new variant builds on the base form only (building
  on another variant is set in its properties); the built-in drawings no longer stack whole
  variants. The further views show every view, the one edited marked, and the 3D picture goes
  to the model on a click; the divider between model and drawings is dragged. A family can be
  set to have no installation plan symbol (automatic for a mounting rail or plate). Every level
  says how many elements the values shown hide, with *Show them pale*. Further pieces and the
  grey elements of the values shown are chosen with a click in 2D. A changed 2D step moves the
  copies at once; a part with a name can be emptied fully; the axes of a vector line up; the
  size of a 2D element is x and y; the tooltip of *when* names the rules; on macOS Backspace
  deletes too.
- **Symbol editor: drawing area as the device is:** the 2D drawing area fills in the variables
  of the texts with the values shown (`{count}` as the number, the parameters by their values;
  *Fill in variables*), the field keeps the expression. An element a rule moves or sizes is
  drawn and chosen where the rule puts it, its own place dashed while chosen; the zero point is
  marked where its rules put it. A turned text is framed along its letters. Choosing an element
  ends the choice of the zero point. Where windows can be, the symbol editor opens in a window
  of its own, and closing that window closes the editor. More fields of the editor are the one
  field of their kind (texts, choices, colours, numbers).
- **Symbol editor: rules beside the fields:** the mark of the rules is a small fork sign beside
  every field that can have rules (Advanced and Expert, 2D and 3D), filled with their number;
  a click makes a rule for that setting or shows its rules. The properties of an element or a
  body say in which values or variants it is hidden, with *Show there again*. The steps of a
  condition in the window of the rules are undone with Ctrl+Z. An element of another layer
  chosen in 2D is marked and scrolled to in *Structure*. The legend stands inside the drawing
  area at its lower left in 2D and 3D; switches of the display that cannot act are not shown,
  and *Fill in variables* is a switch of the drawing area too. The handles of a turned text
  turn with it; the tool *Zero point* ends every other choice; the text of a field with names
  keeps clear of its strip.
- **Symbol editor: hidden elsewhere marked:** what is drawn here and hidden in another variant
  or value is orange on the drawing area, in 2D and 3D, with its line and eye switch in the
  legend. The menus of the editor use the shared fields (a choice with tips, several values of a
  list, a condition over several lines). The circuit breaker and the fuse draw what all their
  poles share in the base form.
- **Symbol editor fixes:** a new rule begun stays a draft when the mark of another field opens
  its rules; what a value changes is taken back one property at a time; "Moved out by" takes a
  formula; notes and arrows stay inside a narrow properties pane; a value taken over from the
  family is shown whole; the kind of a body gives its symbol and name in one place (an extrusion
  is no longer called "Profile" in its properties); the dialog of the level names a setting the
  layers do not keep as the reason a rule stays a rule.
- **Device families:** the fuse is a NEOZED fuse base D02 in 3D (base, collar, screw cap
  and indicator a pole, three for 3 poles) and is called *Schmelzsicherung* in German; the
  residual current device has its test button; the circuit breakers of 1 to 4 poles and the
  socket outlets of 1 to 4 cups (new: quadruple socket outlet) are drawn so that more poles
  or cups build on fewer, with the options lid, IP44, IP55, USB and SPD as layers.
- **Symbol editor fixes:** the line of what a value hides has *Show them again* in 3D as in
  2D; a message stands above the legend of the drawing area; Ctrl+Z in a field takes back
  the whole edit of the field; the condition written as text in the rule window is in the
  language shown; a cylinder or outline turned or mirrored in one variant changes only that
  variant. DXF and DWG drawings are imported as new symbols of the library.
- Family editor: everything of the old symbol editor – align and distribute, semicircle, text mode (Shift+T), fill colour, outline and width factor, attributes and I/O point texts, DXF and SVG export, export as shipped symbol, item number, retired, inputs and conditions, drawing import in a chosen size or into the open symbol, editing a built-in symbol for all placements, library filter by use.
- Family editor: arrow at the edge of the canvas to a selection outside the view, structure by groups or by condition, bodies shown from a number of pieces, a question listing what a deleted value changes, right click on a field to add a change at a value.
- The fuse family offers NH fuse bases NH00 to NH3 with knife contacts beside the NEOZED base.
- **Symbol editor:** every view of the drawing area (schematic, plan, 3D and the pictures of the
  values) has the background of the design, dark in the dark design, instead of the white sheet
  of the pages.
- **Device families with poles:** the number of poles a variant brings (*Number of poles*) is the
  number of pieces of the device: the fuse, the circuit breaker and the residual current device
  build one pole and repeat it, as a socket outlet its outlets. The fuse has ten bodies instead of
  39 (a NEOZED pole; an NH pole of base, two contacts, fuse link and grip, sized NH00 to NH3 by
  rules).
- **Symbol editor texts:** a new symbol is named in the language of the user interface; the
  number is listed with its name shown and `count`; "Visible when" no longer repeats what "Show
  from … pieces" shows; a triangle drawn with *Free curve* is called a free curve, not an arc; in
  German the level *Erweitert* has one name everywhere.
- **Symbol editor: result, display and further pieces:** *Result* on the drawing area shows
  only what the device has with the values shown (nothing grey, nothing pale, no colours) and
  gives the switches back when switched off; *Display follows editing* can be switched off, a
  note over the drawing area says so. Dragging a further piece in 2D or 3D changes the step of
  what it repeats. A variant that builds on another says so on its card and in its settings.
  A body of the base family deleted in a family built on it is hidden there only; the overview
  lists each one with an arrow that shows it again.
- **Symbol editor: small findings:** a text just set has its placeholder *Text* marked, so
  typing replaces it. In *Advanced* an element, body or connection shows *when* beside its
  settings and opens the same window of rules as *Expert*, for rules of one condition (one
  value of one parameter); a rule that says more is read there only. The overview of the rules
  is a table only, the values set by a rule in its colour, filtered by parameter and element;
  a click on a line goes to its setting. The marks *USB* and *SPD* of a socket outlet stand
  above its symbol in the installation plan, between the wall and the cups, beside the feed.
  The zero point of a drawing has rules as the zero point of the model (`set_family_rule` with
  `on` `plan` or `schematic` and `which` `zero`). The mark of the rules of a setting is a
  yellow box with their number, in the properties and in the structure. The grid menu of a
  drawing has *Snap to the grid*.
- **Symbol editor fixes:** a body taken over that is dragged, moved by the arrow keys, turned
  or mirrored while a variant is edited is changed in that variant only (green), not in the
  base form; curved lines that are marked in a colour are drawn whole again.
- **Symbol editor fix:** "Show from … pieces" of a body in a built-in device family now shows
  the number set and can be set back to 1.
