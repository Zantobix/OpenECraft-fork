- **Buildings drawn from walls:** a level can be drawn from walls with a thickness of
  their own (`add_wall`, `set_wall`); doors, windows and penetrations belong to their
  wall (`add_wall_door`) and are there once for the rooms on both sides; rooms and
  outdoor areas are spaces found from the walls round a point or drawn as polygons
  (`add_space`) and follow the walls. Installation plan pages and the 3D view draw the
  walls with their thickness, the floor plan of the layout view shows and edits the whole
  level from its walls (drag a wall, draw walls, doors and windows into a wall, a
  double-click makes a room); `walls_from_rooms` (*Draw this level from walls*) turns rooms
  with outlines of their own into walls. Walls in line are one wall, a closed area becomes
  a room at once (`close_areas`), the wall selected shows its thickness to change and is
  removed with Del, an empty level is opened to draw it from scratch (*Draw the level in
  the floor plan*), symbols and tags follow the zoom. The thickness of a wall is typed or
  one of the usual ones; a door or window clicked shows its width, height, sill, the way it
  opens (double-leaf too) and its side (`set_wall_door`), keeps off the walls that join its wall; the devices
  on its wall stay where they are, step aside when it comes onto them and go back once it has gone; a wall moved takes the doors and windows of its stretch along in
  proportion; devices on walls keep their place in the building when a wall goes or rooms
  join; devices on walls are dragged at their symbols. The walls of the level below are shown
  dashed, and the ends of walls being drawn catch on them and on those of the level. A part of
  the installation menu is placed in the floor plan of a level with a click into a room.
  The wall, door or window selected is edited in the properties pane, with the clear widths
  beside a wall to place it by dimension; dragged walls catch on walls and stop before an
  end would come into a door; doors and windows are dragged onto another wall; devices are
  selected with a click and drawn in circuit colours. Outdoor areas belong to the site, not
  to a building. Setting a wall aside with `set_wall` or the length of a wall of such a room
  keeps the rooms of the level (they could run into each other). A wall made thicker or
  thinner keeps the walls ending at it joined; a wall moved or turned lengthens or shortens
  the walls ending at it, which keep their angle (slanted ones too); walls are split at the walls across them
  (`split_wall`, ending at the faces of a wall crossing them) and joined again by moving them back
  into line or with *Join in line*; a moved wall keeps out of the doors of walls it crosses; devices never hang
  in doors, devices on the outside of walls sit on the outer face, cabinets keep out of moved
  walls; cabinets are selected and dragged in the floor plan of a level; a door is picked at its leaf and
  swing, a window or penetration selected is marked; outdoor areas lie under the rooms (a room is found
  first, so a device set outside goes back inside); the laying of a device's cables is set in the floor plan; outdoor areas of the site
  have a heading of their own in the navigator. The page properties are a pane that docks;
  a facade is chosen in a picture of the building above the options, turned by dragging it;
  a plan page may show an outdoor area alone, however far it is from the building; the
  thickness of a wall is dragged or typed beside the list of the usual ones; *Inner walls*
  are left out on a level drawn from walls; a wall drawn catches on the ends of the other
  walls at whatever angle (*Catch wall ends*, on by default); tags in the floor plan of a
  level keep off the walls; a wall moved ends at its corners with the slanted walls it meets and stops before a wall it carries along would shrink to nothing or turn over; a wall at a piece of a split wall stays joined with the other pieces when that piece moves, so no room is lost; the mouth of a wall ending at the face of another has no line across it; doors and windows keep out of the corners where walls meet at any angle; a wall-mounted cabinet dragged in a floor plan stays on a wall and slides along it (cabinets on a plinth stand anywhere), and one picked shows its properties; a device dragged or placed into an outdoor area goes onto the outside of the nearest building wall unless its part stands on the ground, and one dragged into a room of another building as high goes there (the floor plan shows the walls of those buildings faintly; fitting the view leaves out the outdoor areas and the other buildings); the tags of symbols stacked on a wall running up the page stand one under another right in front of the stack; a wall dragged in a floor plan moves the devices from where they were when the drag began, so that they no longer creep along the walls or onto the other side when it passes over them and back; a dimension plan page has the choice of the view too: a wall of a room or a side of the building with chains of the widths of its walls, doors and windows below and of the heights (sills, tops, levels) beside it; the picture to choose a facade from shows walls at an angle (no gap any more), the doors and windows and the roof; a page changed to another type takes the description of the new type unless it was typed by hand; the icon tabs of narrow panes are larger; an outdoor area lies under the buildings: it is not picked inside a building or its walls, and its name is written out of the buildings; walls are drawn at any angle (along x or z when within 3° of them), with Shift in steps of 15°; a façade page shows a wall at an angle on the side it faces most, as the picture to choose the façade from; rooms are drawn over the outdoor areas, nothing of these shows through a building; the floor plan of a room shows the rooms beside it on its level only; doors and windows go into the corner of a slanted joint up to where the walls meet, without a spike of wall beside them; cabinets show their names in the floor plan of a level; the tabs of a narrow pane show their titles shortened instead of icons; the tags of installation plans take the place of least conflict beside their symbol (off walls, other rooms, symbols, names and each other), turned along walls running up the page; symbols back to back on both sides of a wall are not stacked; a wall dragged leaves the short walls beside it and the devices on it in place; the pen draws walls, window fronts and garden fences (`add_fence`) as paths: a click on the first point closes, Enter ends, Backspace takes a piece back, length and angle beside the pointer; the corners of the walls are dragged and removed as anchor points (`move_wall_corner`, `remove_wall_corner`); the Buildings workspace is gone again (the Buildings pane is in the panel layout one); the room names of installation plans keep
  off the symbols. Walls at any angle: drawn with Shift in 15° steps, by length and angle
  (*Next wall*, *Set wall*), or by *Length* and *Angle* in their properties, mitred at their
  corners in the floor plan, on installation plans and in 3D; rooms closed by them. The
  *Dimension plan* is a page type of its own (*Report: Dimension plan*, *New dimension plan
  page*, `projection=dimensions`) with the options of installation plans but those of the
  devices: it dimensions the walls with their doors and windows, the clear widths of the
  rooms, their areas and the angles of their corners other than right angles. The
  description of an installation plan or dimension plan page is made from what it shows
  (kind of plan, building and level, wall or facade, rooms) and follows its options unless
  typed by hand. A right click on a face of a room in the 3D view opens its
  view, the outside of a wall with its doors and windows; parts made for the ceiling go only on ceilings, parts with a mounting height only
  on walls; outdoor areas show only at buildings near them. Generic outdoor socket outlet (IP54) and outdoor
  wall light with motion sensor ([#277](https://github.com/nilres/OpenECraft/issues/277)).
- **Installation plan pages are reports: views, tags, heights:** nothing is changed on
  an installation plan page any more (the dragging of 0.1.4 moved to the floor plan of
  the building); the page list names it *Report: Installation plan*. *View* in the page properties
  (`set_page projection=`) shows the floor plan, only the ceilings, one wall of a room
  with the devices at their heights (inside, a side of an inner wall or the outside), or
  a facade: a side of the building from outside, every level, with the lights, sensors
  and other devices mounted on it. Tags shortened in *Tags shown as* keep their aspects
  in the order they are written in (`+KIT=SD1-X1`, `-X1.6+F1`), and a tag that would
  cover a symbol or another tag takes another place right beside its symbol, level (turned along
  a wall running up the page only where no level place is free), further into the room rather than
  into a wall; symbols that would lie on each other at a wall
  are drawn one in front of the other out from it, as seen from above, and stand at the
  face of their wall. A device moved into another room takes its location identifier in
  its tag (`move_installation`, `remove_installation`). A room can be an *Outdoor area*
  (`set_room outdoor=true`, no walls or ceiling); devices on the facade in front of it
  belong to it, and the devices of an outdoor area in front of a facade are drawn on it. A
  facade shows the levels and rooms ticked (`levels`, `rooms`), fitted onto the page; a
  floor plan with rooms ticked only them and the walls round them. Tags at walls running
  up the page are turned along them and read from the right; no tag is written into a wall,
  and the tags of stacked symbols stand beside them, one each, on one side. The page
  properties of an installation plan are ordered: view, level or building, rooms and
  levels, scale and contents, sizes. *Height above the floor* in the properties of a device on a wall (and
  `move_installation height=`) sets its mounting height; *Heights* of the page
  (`heights=false`) leaves them out of wall views and facades, *Installation zones*
  (`zones=true`) draws the installation zones dashed on wall views. A new workspace
  *Buildings* holds the buildings, rooms, the installation and the installation plan
  pages beside the 3D view; *Panel layout* stays for the cabinets
  ([#277](https://github.com/nilres/OpenECraft/issues/277),
  [rooms](docs/features/panel-layout.md#rooms)).
- **Paths, levels and facades (review of 09.12.):** ribbon groups *Draw paths* (Wall,
  Window front, Garden fence, Pillar) and *Edit path* (Add anchor point, Delete anchor
  point, Split path; `add_wall_corner`, `wall_to_fence`, `fence_to_wall`); dragged anchor points
  catch on the alignment of other wall ends and show the length and angle of the walls
  they change; walls and corners dragged keep the walls joined and the rooms closed and
  apart; doors and windows are drawn over the corners; room names are larger and keep off
  the symbols; levels are ordered round a *Ground level* line in the navigator by dragging
  (`order_levels`), new as *Empty level* or *Level as projection* (`add_level_from`) and
  deleted from their context menu; a facade on the outside of outer walls (`set_facade`)
  carries the devices outside; routes through a room run straight along slanting walls.
- **Room boundaries, facades and safer editing (review of 10.12.):** a *Room boundary*
  pen (`add_room_boundary`) closes a room without a wall, and rooms are made only from
  walls and room boundaries; the facade of an outer wall is switched on with its thickness,
  filled round the corners of the house, drawn on the plan pages and built in 3D; a length
  typed while drawing and Enter set the next wall; walls dragged show dimension lines and
  angle arcs; walls are moved across (`move_wall`) and garden fences by their ends
  (`move_fence_point`); removing a wall asks first, marking it red; walls ending apart fill
  their corner; two window fronts meeting have glass round the corner; doors and windows of
  slanted walls turn with them in 3D, devices and boards on the plan pages; no device goes
  on a window front and no wall into a door or window.
- **Kinds of path and the grounds (review of 10.12., second):** a path's kind is switched
  in its properties (`set_wall_kind`), a room boundary also to a wall or a garden fence that
  closes the area; a window front (`add_window_front`) is a kind of its own whose glass
  follows its length; removing an outer wall leaves a room boundary and no longer asks
  first; a straight wall split by walls across it moves as one (`move_wall`, `alone=true`
  for the stretch); only the walls that change show dimensions while dragging, with clear
  and outside lengths; a device dragged shows where it will sit; a cabinet on a wall stays
  where it is when a wall is drawn across its room; no wall stands at a corner of two
  window fronts in 3D; the *Grounds plan* (`add_grounds`, `rooms_into_grounds`) draws the
  outdoor areas from garden fences, room boundaries and walls like a level of a building.
- **Stretches, catches and gates (review of 10.12., evening):** a wall dragged moves only
  its stretch between the walls across it (*Alt* the whole straight wall), and only that
  stretch is shown chosen; a window front chosen is framed and moves past the glass at its
  corner; the angle of a turned wall is shown at both ends with the angle beside it; a
  device dragged is shown only where it can go; a cabinet on a wall goes along with it and
  keeps out of its doors and windows; the catches on the grid (new), in line with the walls
  and on wall ends are switched in a bar at the top of the plan; outdoor areas are drawn
  see-through, without a second outline and only on the grounds plan, which their heading
  in the navigator opens (old areas taken over on the way); an outdoor area clicked in 3D
  shows the site; an outer wall removed becomes a thin room boundary; garden fences take
  gates (`add_wall_door` with `kind=gate`).
- Review of 11.12.: the levels in the navigator and the rooms with enclosures in them fold
  with an arrow, folded at first, and rooms and enclosures are deleted from their context
  menu; a room shown when the project opens shows its floor plan, an outdoor area that of
  the grounds; taking away the wall between two rooms no longer crashes; a stretch dragged
  across between walls ending on it from both sides keeps its neighbours straight; a window
  front moves freely beside another one; while walls are dragged a turned wall shows one
  angle, the clear and outside lengths stand on lines of their own on the wall dragged and
  the tags of the devices are hidden; the facade is dashed over doors; the ground floor
  shows the outdoor areas of the grounds framed; garden fences on a level of a building go
  onto the grounds plan and close in an outdoor area there; room boundaries and fences have
  their length and angle in their properties.
- Review of 11.12. (second): the angle between the two walls at a corner dragged is shown in
  the middle; a window front at a corner dragged turns upright; a stretch dragged out comes
  back in without stubs; the facade is dashed over windows too and a window front has none;
  an outdoor area follows its fence dragged, also one taken over without a point of its own;
  the door tool is called Door / gate; the plan of a building shows of an outdoor area of
  the grounds only the devices at the building, switched on and off by ticking the area;
  the level of the grounds is called Site where a level is chosen; a gate stands in 3D with
  its posts and leaf.
- Review of 11.12. (evening): a page of the grounds draws the floor plans of the levels of the
  buildings ticked in its properties (*Floor plans*, `set_page levels=` with building and
  level), fitted onto the page with them; a garden fence stands in 3D as posts, two rails and
  boards in the colour of wood.
- Wall artefacts: a corner dragged to another angle no longer leaves the end dragged standing
  out beyond the other wall as a spike (the other wall turns so that the end is at its outer
  face), and no drag of an anchor point, a wall or a stretch leaves an end standing free; a
  test drags the walls of a house at random and checks every drag.
- A new project shows the site in the navigator with the heading of the outdoor areas and an
  entry *New building*, so that the grounds and a building are started there.
- Everything the editor does with walls has a command for scripts and MCP too: `join_wall`
  joins split walls again, `add_pillar` sets a pillar, `move_wall_door wall=` moves a door or
  window onto another wall, and `set_room_wall length=` on a room drawn from walls moves the
  wall of its level as its properties do; a cabinet on a wall placed with `place_in_room`
  keeps out of its doors and windows as when it is dragged.
