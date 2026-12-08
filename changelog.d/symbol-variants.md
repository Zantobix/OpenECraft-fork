 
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
  Socket outlets are flush- or surface-mounted (option group *Mounting style*), with or
  without a hinged lid, IP44 or IP55 (option group *Degree of protection*); type E
  (FR/BE) with its earth pin stands beside type F. Presets of a family (named
  combinations of a variant and options, such as the outdoor socket outlet: surface-
  mounted, hinged lid, IP55) are listed in the Insert center under their family and
  offered in the device properties; devices of the former outdoor family are read as
  type F with them. Each family has a main page in the symbol editor (name, base family,
  suggested texts, presets, values, product series, products); users make their own
  base families; a device can take another product series than the project's.
  The symbol editor and the Insert center show where a family comes from (built
  in, the user's library, the project); the 3D view of the symbol editor shows what the
  part is mounted on (mounting rail TS35 as in the panel layout, flush box, wall) and the
  origin of its model. The product overview of a family is written in the normal size.
- **Symbol editor for families and symbols**: the user's library in a window of its
  own with a ribbon, the panes *Options and variants* and *Settings* as tabs like the
  panes of the main window, variants and options reordered by dragging, drawing tools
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
