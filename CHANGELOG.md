# Changes

What a program that depends on Ljós changes when it moves to a newer one.
The rest is in `git log`.

## Unreleased

- `ljos bundle` with `--with user-qml` or `--inspector` builds in every model
  of `Ljos.Models` (`XmlListModel`, `FolderListModel`, `JsonListModel`) when
  the application imports it. What a user's file makes was not found without
  `--with xml` or `--with folderlistmodel`.
- On Linux a program with a `SoundEffect`, or a `MediaPlayer` with an
  `AudioOutput`, no longer wakes for a sound that has loaded and not played
  (#2298).
- `ljos bundle` builds in what a file that imports `Ljos.WebRtc` or
  `QtWebEngine` needs; it left the part out without a word. In a set
  (`--dylib`) each is a library of its own, and Chromium lies in `lib/cef/`,
  377 MB. A program of one file that shows web pages is refused: build a set.
  `ljos_dylib` has no `webengine` or `webrtc` feature any more, and nor has
  `ljos_shell`: turn on the feature of `ljos`. A host that runs `ljos_shell`
  itself calls `ljos_webengine::register` or `ljos_webrtc::register` in its
  setup.
- `cargo install --git` of `ljos_cli`, and the first `ljos bundle` on a
  machine, no longer fetch the qtdoc corpus, which only the tests read. In a
  checkout, `mise run setup` fetches it as before; by hand it is
  `git submodule update --init --checkout --depth 1 corpus/qtdoc`.
- PDF is a crate of its own, `ljos_pdf`. The facade's `pdf` feature is what it
  was. A host that depended on `ljos_quick` and `ljos_controls` with their
  `pdf` feature depends on `ljos_pdf` instead and calls
  `ljos_pdf::register(&engine)`. `ljos_quick::pdf` is gone.
- `ljos bundle` builds media in for a program whose QML imports
  `QtMultimedia` or `Ljos.Media`, sound and the system's cameras included,
  without `--with media`. In a set (`--dylib`) media is a library of its own,
  `lib/ljos/libljos_media.so`, which the program loads at that import.
  `ljos_dylib` has no `pdf`, `media`, `media-audio` or `media-camera` feature
  any more: a program that turned one on there turns on the feature of `ljos`
  alone.
- A `MediaPlayer` without an `AudioOutput` no longer opens the sound device,
  which on PipeWire woke the program about a hundred times a second for as long
  as it ran.
- A `javascript:` address given to `WebEngineView`'s `url` runs in the page
  shown and no longer goes through `navigationRequested`, as on Qt. A handler
  that refused such an address there is not asked any more: check an address
  from outside before giving it to `url`.
- A `WebEngineView` given another `profile` loads its page again in that one,
  as on Qt, where it used to stay in the old one: its history and what the
  page held are gone. Right after a `stop()` or `reload()` that drops a `url`
  just written, `url` still says the one written, until the handler is done.
- `RuntimeLoader` is a type of `QtQuick3D.AssetUtils`, as on Qt, and no
  longer of `QtQuick3D`: a file that names it writes
  `import QtQuick3D.AssetUtils`.
- `ljos check` refuses, in a file of Ljós's API, a key an enum does not have
  (`Text.HAlignment.AlignRigth`).
- `ljos check` refuses, in a file of Ljós's API, a write that a script never
  makes: to a property declared `readonly`, to one a native type gives only to
  be read (`area.pressed`, `note.contentWidth`), to a function, an enum's key
  or an object's id. Such a write throws a `TypeError` where it runs. As in
  TypeScript, `list[i] += 1` is held to `list[i]` being there (write
  `list[i] = (list[i] ?? 0) + 1`), and `[o.p] = [{ … }]` and
  `for (o.p of [{ … }])` to the keys that `o.p` has. So is a literal with
  `as const` after it, wherever it is given.
- `ljos check` reads `said ?? {}` as TypeScript does, in a file of Ljós's API:
  the `{}` is taken in by the type of `said`, whose keys can still be read. So
  is each literal written beside a wider type after `||`, in `on ? a : b`, in
  an array and in what a function returns or yields. The left side of `??` and
  `||` types a literal or a function written as the right one (`xs ?? []`,
  `run ?? (n => n + 1)`).
- `low < mid > (high)` in a QML file's scripts, in a `.js` file and under
  `pragma Scripts: JavaScript` is two comparisons, as on Qt, and
  `size(low < mid, high > (low))` has two arguments: only a typed `.ljos`
  file, a `.ts` and an `.lts` read type arguments there. `<int>low` is a
  syntax error in QML, as on Qt: write `low as int`. `ljos migrate` writes
  `(low < mid) > (high)` in a file whose scripts become TypeScript.
- A type's name read as a value prints as on Qt (`QtQuick/Text`), and
  `Object.keys(Text)` is empty: a type's keys are read by their names. Only
  `Easing` and `Calendar` list theirs, as on Qt. `item[key]` gives what the type
  of that name attaches.
- A group has the change signals of its properties, as on Qt:
  `border.widthChanged`, `anchors.topMarginChanged`, and the handlers
  `border.onWidthChanged` and `border { onWidthChanged: … }`. A Rust type
  names a signal that is not the property's name and `Changed` with
  `#[ljos(notify = "leftBorderChanged")]`.
- `onXChanged` is told of the first value of a binding in every file an
  object is made by, as on Qt. A file that gave a component's property a
  handler heard nothing when the component's own file bound the property.
  An array or an object literal is told too.
- What a file gives an alias it declares itself wins over what it gives the
  alias's target, as on Qt, if the target is written inside the object that
  declares the alias. The alias's handler is told of the value. An alias
  through an object a property holds is told of the first value of a binding
  on that object.
- `Rectangle` has `border.pixelAligned`, true unless it is given: a border is
  drawn a whole number of the display's pixels wide, and one under half a
  pixel is not drawn. Set it to false for the width as given.
  `ljos_quick::RectanglePaint::paint` takes the scale of the display.
- `Object.keys(Qt)` and `for (… in Qt)` list the members of `Qt` and not its
  constants, as on Qt. A write to a constant does nothing. A script may still
  put a member of its own in the place of one of `Qt`'s functions.
- A string written with half of a character (`text: "a\ud83d"`) has the length
  it has on Qt. The half was read as five characters. One a script makes
  (`"😀"[0]`, `String.fromCharCode(0xd83d)`) reaches a property, a signal and a
  native function, where it was refused and read as `undefined`.
- A `.js` file is a module, too, when its only sign of one is an `await` at the
  top level before an object, a `!`, a `~`, `++`, `--`, `of`, `using` or a
  regular expression, or one inside brackets whose operand is on the next
  line. It was read as a script and refused.
- `ljos migrate` and `--compat lower` leave a signal's parameter in its
  handler as it is written where it has the name of a member Ljós renames
  (`signal picked(string color); onPicked: shown = color`); it was read as
  the member. A file is kept where the signal's declaration is not seen and
  the script reads such a name, and where Ljós's name for a member is a
  local, an id or a nearer object's member at the place it is read.
  `qml_compat::Root` has the `signals` of a file, and `Natives` may say the
  `signal_parameters` of a type.
- `MetaObject`'s `methods` and `enums` are `Arc`s, as its properties and
  signals are: a type shares those it inherits with its base.
- In a `.qml` file any object gives the types in scope by their names, as on
  Qt: `item.Text`, `item["Panel"]`, `const { Theme } = item`, the `Qt` of the
  file, and what an import is named (`item.C.Button`). They were `undefined`,
  except a type of the runtime's that attaches. A component of the project's
  is found where a script or a string of the file writes its name, and not by
  a name put together as the program runs. A file of Ljós's API reads a type
  by its own name, as before.
- A name in a file is only ever a type of what the file imports. A native
  singleton, or a type that attaches, of a module the file does not import
  was found by its bare name when the imported module had none registered in
  Rust: an application's own `Theme` took the place of the `Theme` of
  `Ljos.Controls`. Of two imported modules with the name, the one imported
  last has it; a `.qml` file asks `QtQuick.Controls` after all the others,
  wherever its import is. A file that relied on it needs the import. A
  singleton of a module the build did not know is found through an import's
  name too (`import App as A`, `A.Theme`), and was `undefined`. The same
  holds for a `Binding`'s `property: "Layout.fillWidth"`, looked up in the
  Binding's own file, and for a name given to `createObject`, looked up in
  the file of the script and then in the component's, or to
  `incubateObject` and `Loader.setSource`, looked up in the file of the
  script alone. The file of the script is the one the running function is
  written in, also when `Qt.callLater`, a promise or another file calls it.
  A `.js` file has the imports of the file that imports it; one with
  `.import` lines has those alone, and a `.pragma library` or an `.mjs`
  none.
  `Engine::singleton_by_name` gives `None` for a module that neither has the
  singleton nor brings a module that does (`Engine::register_import`).
- A `var` given a list of objects (`property var l: root.children`) holds
  that list, as on Qt, and no longer a copy of it: what is pushed to either
  is in both. The same goes for a signal's argument, a property given to
  `createObject` and `Qt.binding`. `Array.from(list)` makes a copy. A list of
  values (`list<int>`) is copied still.
- `ljos i18n extract` and `ljos migrate --catalogue` keep what a translator's
  tools wrote in a `.po` file that is already there: the header's fields and
  comments, gettext's plural forms and `#|` lines. They set `Language` and
  `Content-Type`. A blank line in a `.po` file no longer ends a message, as in
  gettext, and a plural form left out (`msgstr[0]`, then `msgstr[2]`) is an
  error.
- Code compiled ahead of time no longer throws where it has no operation for
  what a call gave it: the script does it, so a release build gives the
  value a debug build does. An expression that uses what a function that was
  not compiled gives, or a native method that may change something, now runs
  as a script. A binding could call such a method twice.
- A native method called by code compiled ahead of time is given the fields of
  an object literal: `component.createObject(parent, { n: 5 })`,
  `Loader.setSource` and `StackView.replace` ignored them.
- `WorkerScript.sendMessage([1, 2])` gives the worker an array, as on Qt. It
  was given an object of the indices, as it is for a `list<>` property, unless
  the array was inside another value.
- A native method whose parameter is an `AsPassed` is given a script's array as
  that array, which a `Value` parameter cannot tell from a `list<>` property.
- `property var copy: ints` holds a copy that makes what `push` and its like put
  into it an `int`, when a binding without a script gives it as when a script
  does.
- `#[ljos(invokable, reads_only)]` says a native method only looks something
  up. Code compiled ahead of time that uses what it gives stays compiled.
  `MethodDecl` and `MethodInfo` have the field `reads_only`.
- An object given to a `point`, `size`, `rect`, vector, `quaternion`, `color` or
  `font` gives it its members wherever it is given, each converted as
  JavaScript does, as on Qt 6.11: `"3"` is 3, `null` is 0, `"3px"` is NaN, and
  one the object lacks stays as the type has it. Code compiled ahead of time
  gave `0, 0` through a `Binding`, a state, a signal or a list. A `font` takes
  all its members and not six of them, a `color` its `hsvHue` and the others
  too. A `PropertyAnimation`'s `from` and `to` and a `PropertyAction`'s `value`
  give the empty value of an object, as on Qt. `createObject` converts a member
  as it does a property, as on Qt: `null`, `"3px"`, `{}` and `[4]` are told as
  no number, and the member stays as the type has it.
- An object of the scene given to one of those types (`property point at:
  someItem`) gives it the properties it has by the names of the members, read
  once, as on Qt; it was refused with a warning. An array given to a
  `list<point>` makes its entries of the objects in it.
- In a QtTest file, `wait`, `tryCompare`, `tryVerify`, `SignalSpy.wait` and a
  case's `when` give a `Worker` or `WorkerScript` the time it needs, up to as
  long as the wait is. They passed no real time at all, so an answer was seen
  only if the worker's thread was quick. A check that fails after a wait a
  worker outlasted says so.
- `ljos migrate --write` writes a file only over the text it read. One you
  save while it runs keeps what you saved: the run is undone, names the file
  and exits with status 2. A run you stop with Ctrl-C or `kill` puts back
  what it wrote, with the status 130 or 143. One that is stopped with no
  time to leaves `.ljos-migrate`, and the next `ljos migrate --write` there
  puts the files back first. A second run on files a first is writing is
  refused.
- `ljos_compiler::rename::LtsRename::apply`, which the authoring server's
  renames use, writes no file over an edit saved since the plan either.
- In a QtTest file, the same waits and `when` give a server the application
  has a `WebSocket` open to the time they last, and end once what they wait
  for holds. In a test that lets time pass (a scenario's step, `ljos:test`, an
  agent's `advance`), what a timer sends a `Worker` on the way is answered in
  that time, too.
- `ljos test` says where the mistake is in a component that does not compile
  and that a test uses (`Twice.ljos:5:1: Unexpected token`). It said `No such
  file`, of a `.qml` file even where the component is a `.ljos` one.
- `ljos fmt`, `ljos i18n extract` and the authoring server's `qml_format` and
  `qml_edit_apply` write a file only over the text they read, too. One you
  save meanwhile keeps what you saved: the command names it, says it can be
  run again and fails, and `ljos fmt` still lays out the other files. They
  put a new file in the old one's place, so a hard link to it keeps the old
  text and its directory has to be writable.
- `ljos test` follows no link, as a run, a build and `ljos check` do not: a
  test that imports a script, a shader or a module that is a link, below the
  tests or outside them, fails with `it is a link, which the compile does
  not follow`. A component file that is a link is no type of the tests, and
  is told as `left-out`. Import the file itself, by its own path.
- `ljos android run --watch` starts when the port it listens at is taken on the
  phone: the phone chooses its own (`adb reverse tcp:0`), and only that one is
  given back at the end. It could stop with `cannot bind listener: Address
  already in use`.
- A script, a shader or declarations that are there and cannot be read are
  told as `left-out`, and a file that imports such a script or shader does
  not compile. A `.ljos` file that is a link keeps its name: the `.qml` file
  beside it is not read for it.
- A script a `qmldir` lists (`Prices 1.0 prices.js`) is known by that name to
  the files that import the module or the directory, and to those beside the
  `qmldir`. One that is listed and not there is an error where it is read.
- A `.ljos` file imports such a script by its name
  (`import { Prices } from "./kit/"`) or reads it through the name of the
  directory (`Kit.Prices`), and a script's own `.import Shop as S` has
  `S.Prices`. `ljos check --tsc` knows what the scripts behind the name of an
  import export, and no longer says `Cannot find name 'S'` of one.
- Of the lines of a `qmldir` that list one script name for several versions,
  an import reads the one Qt does: `import Shop 1.4` the newest of 1.x up to
  1.4, `import Shop` the one with no version, else the highest minor number.
- A file in another directory than its module's `qmldir` reads the type beside
  it, or what it imports, before a script of that name its module lists, as in
  Qt.
- The `.js` and `.mjs` files among the `QML_FILES` of a CMake module are
  scripts of the module: by their file name where it starts with a capital,
  or by their `QT_QML_SOURCE_TYPENAME`.
- In a `.ljos` file, `ljos check` takes a name imported by name that is also a
  JavaScript global's (`import { Map } from "./Map.ljos"`) for what the file
  imports, as the program does.
- In an application its users change, a user's version of a script a `qmldir`
  lists counts for the files that read the script now, the user's own among
  them. One that does not parse leaves those as built, and no other file.
- A type the `qmldir` of a directory lists (`Badge 1.0 parts/Tag.qml`) is known
  by that name to the files that import the directory by its path, and to those
  beside the `qmldir`, with or without a `module` line, as in Qt. It comes
  before a file of the name. An `internal` type is one for the files of its
  module or directory alone: a program that named one of a module it imports
  is now told `unknown-type`, as Qt refuses it. `ljos migrate` and a build
  cut down to what the program uses read the lines too.
- `ljos check` warns (`unlisted-singleton`) of a `.qml` file with `pragma
  Singleton` that no `qmldir` has a `singleton` line for: it is an object in
  Ljós, and has none in Qt. The warning says the line to add, or the one
  that lacks the word.
- In a `.qml` file, and in the scripts it imports, a type, a listed script or
  an import of the project's that has the name of a JavaScript global
  (`Map.qml`) comes before the global, as in Qt. So `new Map()` beside a
  `Map.qml` is a TypeError: rename the file, or make the map in a script that
  is a `.pragma library`. A `.ljos` file keeps the global, and
  `global-shadow` warns of the clash.
- `qml_edit_apply`, `blocks_list` and `binding_tier_explain` read a `.ljos`
  file as TypeScript, as `ljos check` does: one with a line that calls a
  function named `as` is no longer refused, and an edit that would start a
  line with a cast is. In Rust the functions of `ljos_edit` that read a file,
  and `ljos_fmt::same_tree`, take the file's `Scripts`: `Scripts::Typed` for
  a `.ljos` file, `Scripts::Qml` for a `.qml` one.
- A form (`Meter.ui.qml`, `Meter.ui.ljos`) is named `Meter` wherever a file
  is named after its component. A file that reads its type through a
  namespace (`P.Meter.Loud`) runs, `import { Meter } from "./Meter.ui.ljos"`
  is accepted, messages say `Meter`, and hot reload compiles the files that
  use a form again when it changes. `Engine::register_file_type` registers a
  library's form without the `.ui`.
- `ljos migrate` gives a type of the project's that a script in the file reads
  by the name of a JavaScript global a name of its own in the `.ljos` file
  (`import { Map as MapItem } from "./Map.ljos"`), where the bare name is the
  global. A file whose script reads an inline component, an import or a listed
  script of such a name stays `.qml`: give that another name first.
- `Item` has `containmentMask`: another item, or an object with a
  `contains(point)` function, that says which points are in the item for
  `contains()`, `childAt()`, the pointer, hover and drops, outside its
  bounds too. A Rust item that compares a point with its `width` and
  `height` to know whether the pointer is on it asks
  `ljos_quick::contains_point` instead. A `ljos_render::PaintItem` made by
  hand has a `hit_beyond`, false for a node hit in its rectangle alone.
- A `TextField` or a `TextArea` takes the keyboard, as on Qt, once a press has
  gone sideways past `Qt.styleHints.startDragDistance` or is
  released, and no longer at the first move: a hand that trembles still makes
  a `pressAndHold`, and a drag up or down that a `Flickable` takes leaves the
  keyboard where it was. On a click `released` is told before the field has
  the keyboard and the cursor has moved. A double click selects its word at
  the second press.
- A `DropArea` takes no drag over a part of it that the `clip` of an item it
  is in cuts away, as on Qt.
- A `ListView` or `GridView` runs `populate`, `add` and `remove` for every row
  of the change that is in view, each told its own row, as on Qt, and no
  longer for one row alone. Rows out of view run none. An animation of `x` or
  `y` in them that names no `to` ends at the row's place, not at 0. Every row
  on its way out is there until its transition ends, and takes the pointer: a
  list whose rows are picked disables them in its `remove` or `exit`, with
  `PropertyAction { property: "enabled"; value: false }`.
- A `ListView` or `GridView` whose rows are cleared and filled again in one turn
  stays where it was scrolled to; one with a `snapMode` goes to a row's start
  after its rows were laid out anew, and the end of its content is a place to
  rest at too. A `GridView` keeps its `cellWidth` and `cellHeight` when they are
  given 0 or less (#1951).
- `itemAtIndex`, `itemAt` and `indexAt` of a `ListView` or `GridView` answer
  only for rows the view has laid out, not for a current row it was scrolled
  away from; `currentItem` still has that one (#1952).
- A `ListView` or `GridView` given another `model` has the first of its rows
  current, as on Qt, and no longer the number it had: `currentIndex`,
  `currentItem` and `count` are the new model's at once, and in
  `onModelChanged`, which may choose another row. A `currentIndex` given in the
  same change stays, and so does a -1 that a script gave. A `PathView` whose
  rows are all taken, or whose `DelegateModel` gets another model, starts again
  at its first row too (#2127).
- What a script does to the rows of a `ListView` or `GridView` in one turn is
  told once, with the layout: `currentIndex` after a `move()`, and neither
  `currentIndex` nor `count` for what was changed back. A `currentIndex` a
  script gives after it changed the rows is one of the rows as they are then,
  also when it is the number that was read before (#2127).
- `positionViewAtIndex()` of a `ListView` or `GridView` with a `snapMode`, or
  with `StrictlyEnforceRange`, goes to the nearest place the view can rest at,
  as on Qt, and `SnapPosition` puts the row where the highlight range begins
  (#2127).
- `count` of a `DelegateModel` is 0 while it has no `delegate`, as on Qt. The
  rows are counted by its `items.count` meanwhile (#2127).
- `moveItem()`, `takeItem()` and `removeItem()` of a `Container`, `TabBar`,
  `SwipeView`, `MenuBar` or `SplitView` tell `contentChildren` first and
  `currentIndex` after it, once, with the item that is current then (#2129).
- `contentModel` of a `Container` or a `Menu` is there from its creation, as
  on Qt, so a view declared inside keeps the `currentIndex` it is given. A
  native type makes what bindings find from the start in
  `#[ljos(on_create)]` (#2127).
- `ljos::accessible::register_accessible_defaults::<T>` gives a native type
  its role, name and description for an assistive technology, with no
  dependency on `ljos_quick`. What the author says with `Accessible` wins.
- On the web, a component crate measures text outside a paint with
  `ljos::item::with_text_engine`, and has `Engine::untrack`,
  `Engine::effect_in` and `Engine::stop_effect`. `untrack` of a base's
  properties, effects and the accessible defaults need a ljos-web runtime
  that knows them. With an older one `effect_in` returns an error.
- The items of a hidden `Window`, and of one in a hidden or disabled
  `WindowContainer`, keep their `visible` and `enabled`, as on Qt: hiding a
  window no longer makes them read `visible: false`. An animation of an
  item that nobody can see still asks for no frames. A `Timer`, or an
  animation of an object that is no item, that ran by an item's `visible`
  runs on in a hidden window; ask `Window.visibility` too. A Rust item asks
  `ljos_quick::on_screen`.
- A `Window` that belongs to a hidden one waits for it, as on Qt: declared
  or told `visible: true` meanwhile, or given a `visibility`, it reads
  `visible: false` and is shown a turn after the window it belongs to. That
  also holds when both are declared visible: in `Component.onCompleted` the
  inner one is not shown yet. `show()` still shows it at once, and
  `transientParent: null` makes it wait for none. A window in a
  `WindowContainer` is shown and hidden with the container.
- `children.push(item)` with an item that is a child already moves it to the
  end, as on Qt, and `flickableChildren.push` does the same; `data.push`
  leaves it where it is. A `push` onto a list of objects (`children`, `data`,
  `states` …) throws `TypeError: Type error` and pushes nothing when an
  argument is no object, and warns `List didn't append all objects` when an
  item was there already or could not go in.
- An item pushed to the `contentChildren` of a pane or a popup it is in goes
  to their end, as on Qt. A window, a `ScrollView` and a `DialogButtonBox` no
  longer list an item twice.
- What a script gives an item's `resources` is in its `data` too, once, and
  what it takes out leaves `data`, as on Qt. An item given to `resources`
  keeps the parent it has.
- An object that is not an item and is put in an item's `data` by a script,
  or in what stands for it (`flickableData`, a pane's or a popup's
  `contentData`, a 3D node's `data`), belongs to that item from then on, as
  on Qt: it is destroyed with it. Put it in `resources` to list it only. A
  3D node put in a `View3D` keeps its owner. A `Controller`, a gesture and a
  pointer handler act on the item they were last put in the `data` of.
- A `Flickable` or a view scrolls when its `contentItem` is moved, from the
  file, a script, an animation or a `Binding`: `contentX` is then `-x`, past
  the bounds too. Such a write moved the item and left `contentX` as it was.
- `visibility: Window.AutomaticVisibility` no longer shows a hidden
  `Window`: it leaves that to `visible`, as on Qt. A hidden window told
  `Window.Hidden` stays hidden when its `visible` is set to true; give it
  another `visibility`, or call `show()`.
- A model that has its rows from itself no longer ends or hangs the program.
  A `DelegateModel` given a `DelegateModel`, itself or another, or an
  `ObjectModel` has one row, that object, as on Qt; it had the other's rows,
  or a delegate for each of the items. What would close a ring
  through a `SortFilterProxyModel`, a `ComboBox`, a `SearchField` or a header
  view is not used, with a warning, until it has its rows from elsewhere. A
  view in a row of a `DelegateModel` counts that model's rows and has no item
  for them. A model written in Rust that reads another says which in
  `ItemModel::reads_from` and takes it through an `ljos_engine::RowsGuard`.
- `StackView.push`, `replace` and `initialItem` with an object among the
  pages that is no page (a `Window`, a `QtObject`) take none of the pages,
  as on Qt, where they took the others. `pushItems` and `replaceCurrentItem`
  do the same.
- An item taken out of the `contentData` of an `ApplicationWindow`
  (`length = 0`, `pop()`, `= []`) leaves the window, and one taken out of the
  `contentChildren` of a `DialogButtonBox` leaves the box and its `count`, as
  on Qt. They stayed where they were, and on the screen.
- `DialogButtonBox` and `MenuBar` are of the type `Container`, as on Qt. They
  have `currentIndex`, `currentItem`, `contentModel`, `insertItem()`,
  `moveItem()`, `takeItem()` and the other members of one, go in a
  `list<Container>`, and an item put in or taken out moves the current index as
  in any container. A box keeps its buttons in the order of the platform:
  `itemAt()`, `contentChildren` and `contentModel` have the order the buttons
  are shown in. `moveItem()` of a bar moves the menu of the item too.
- A menu given to `addMenu()` or `insertMenu()` of a `MenuBar` it is in already
  stays where it is and is warned about, as on Qt.
- A program that uses the toolkit's own controls no longer needs the JavaScript
  engine for them, but for `QtQuick.Pdf`'s views, whose links open in the
  browser.
- Properties of the controls that hold an object say of which type, as in Qt:
  `AbstractButton.action` is an `Action`, `MenuBarItem.menu` a `Menu`,
  `Popup.enter` a `Transition`, `ButtonGroup.group` a `ButtonGroup` and so on.
  `ljos check` knows their members, and another object is refused.
- So do the object properties of the other types: `ListView.view` is a
  `ListView` and `GridView.view` a `GridView`, a handler's `target` and
  `parent` are an `Item`, and `Flipable.front`, `KeyNavigation.left`,
  `ViewTransition.item`, `Window.window` and more have their type, as do the
  transitions of `Ljos.Layout`'s `Row` and `Column`, `Capture.item`, a PDF
  type's `document` and the camera and microphone of a `MediaTrack`. A handler
  held by an object that is no item has no `parent` and no `target`, as on Qt.
- What an `Instantiator` inserts in a `MenuBar`, `TabBar`, `DialogButtonBox`,
  `SwipeView` or `SplitView` that is still being made is in the content item at
  once, as on Qt. Its `parent` was the component the style gives.
- A `SplitView` takes what is given through its `contentItem`
  (`contentItem.z: 2`), as the other controls do. It was refused.
- An item put in a container whose `contentItem` is null has no parent, as on
  Qt. It stayed where it was shown before.
- `ljos check --tsc` knows the project's own components: what their signals
  hand a handler, however it is written (`onTurned`, `dial.onTurned`, in a
  `Connections`), the arguments of their signals and functions, and their
  properties, with those of the components they are built on. The parameters of
  such a handler were `unknown`, so a file `ljos check` accepts was refused.
  `ljos check` types them too where the signal names a type of its own file's.
- `ljos check --tsc` types what a file reads of every module it imports, under
  an alias too, not only of `Ljos.Ui`, `Ljos.Layout` and `Ljos.Core`:
  `tabs.currentIndex` of a `TabBar`, a model's `count`, `Motion.enterPanel`. It
  also knows a value imported by its name (`import { twice } from "./rows.lts"`),
  the project's components as types and values (`Dial`, `Kit.Knob`,
  `Dial.Flat`, a singleton), `Clock.now`, `Instant.of`, `App.hints`, `list<T>`,
  and `plural` and `t` in a delegate with a `required property`. Files
  `ljos check` accepts were refused for each of them.
- `ljos check` reads a script's type another component names
  (`signal picked(value: Text.HAlignment)` beside `import * as Text from
  "./rows.ts"`) as that component does, though a type in scope has an enum of
  the name. `ljos check --tsc` takes a signal or function whose parameters are
  called `class`, `rest` or the same twice, and says in a component's file what
  TypeScript says of it only where it is used, which it said nowhere.
- A handler in a `Connections` on a property (`target: root.dial`), and one
  written as a function on any target (`function onTurned(by) { … }`), takes its
  parameters' types from the signal, in `ljos check` and `ljos check --tsc`. It
  was told to write them.
- `contentChildren[0] = item` and `splice(0, 1, item)` on the content lists of
  a `Pane`, a `Popup` and an `ApplicationWindow` put the item in the place of
  the old one, as on Qt. The assignment did nothing and `splice` threw.
- A native list (`states`, `transitions`, `data`, `Pane.contentChildren` …)
  takes objects of the type it holds, as on Qt. An object of another type is
  not added and is warned about; `null` is an entry of the lists that have
  room for one and an error in the others. A script may make a list longer
  (`length = n`) and use `push`, `splice`, `shift`, `unshift` and `sort` where
  Qt lets it, and a write past the end of a native list does nothing.
  A length over 16,777,216 is a `RangeError`, and a `ButtonGroup` and an
  `ActionGroup` keep their checked member through `sort`, `reverse`, `splice`
  and a write to an entry.
  A `list` property of a Rust type must say what it `holds`
  (`#[ljos(list, holds = "Item")]`, or `"QtQuick.Item"` in a type of another
  module), and says `nulls`, `takes_any` or `replaces` where that is so.
- Changing the `sprites` of a `SpriteSequence` starts it over with the first
  one, as on Qt.
- A file may give members to the `contentItem` that a type makes for itself:
  `contentItem.z: 1` in a `Flickable`, `ListView`, `GridView`, `ScrollView`,
  `ApplicationWindow`, `Pane` or `Popup` and the types made from them. They
  were refused with a warning.
- `Window.contentItem` is an item in the window and no longer the window
  itself, as on Qt: a name, an opacity or a place given to it is not the
  window's, and it has the active focus while no other item of the window
  does. The window's items have it for their `parent`, and an item cannot
  anchor to the window: write `anchors.fill: parent`. An `ApplicationWindow`
  has such an item around its bars and its `contentItem`, which is what
  the attached `Window.contentItem` names. In Rust,
  `ljos_quick::window_root` gives it for a window.
- A file may give members to more of the objects a type makes for itself:
  the `textDocument` of a `TextEdit` or `TextArea` and the
  `cursorSelection` of these and of `TextInput`, the `items` and
  `persistedItems` of a `DelegateModel`, the `videoSink` of a
  `VideoOutput` and the `loggingData` of a `ParticleSystem3D`.
  They were refused with a warning.
- A file that gives a member through a property that holds no object
  (`contentItem.z: 2` in a `Slider`, `sub.x: 5` where nothing gave `sub` an
  object) is refused where it is made, as on Qt: `Cannot set properties on
  sub as it is null`, at the property's name. It was made without the member,
  with a warning that the property does not exist. A `Loader` has the status
  `Loader.Error`, `createObject` answers `null`, and a reload keeps what
  runs. Give the property an object in the same file or in the type
  (`sub: Item { x: 5 }`), or give the member by a `Binding`. A name on the way
  that no type has is warned about by that name alone.
- A `Window` is no page of a `StackView` or a `StackLayout`, as on Qt. A
  StackView given one warns and keeps the page it shows, and a StackLayout
  leaves it out of its `count`.
- Without a window host, only the scene's own root `Window` is drawn while
  it is not shown. A hidden `Window` declared in an `Item`, or made by a
  `Loader` or a `StackView`, is no longer drawn there: show it.
- A file that gives a member of a value (`font.pixelSize`, `area.x`)
  something it cannot take is refused when it is read, as it was for a
  property: a member the type does not have, a literal of another type, a
  member that is only read (`rect.left`), and any member of a read-only
  value (`childrenRect.width`). So is one that reaches a read-only property
  through aliases, and a value of another type given to what a type attaches,
  however deep (`Drag.hotSpot.x`, `ScrollBar.vertical.size`). These were
  warnings while the file ran, or nothing at all. In a build with Qt's type
  table, so is a member given through a name the object does not have
  (`current.text` where there is no `current`), as on Qt; without that table
  such a file still runs, and the log tells of it.
  `ljos check` in a build without Qt's type table only warns of a
  member it does not know, as Qt may have it. A value type a program
  registers is checked by what its `CustomType` says: `members`, and `with`
  for which of them are written.
- A type attaches only what it declares itself, as in Qt: `RowLayout` is a
  `Layout`, and `RowLayout.fillWidth` is undefined where it had `Layout`'s
  value. So is `TreeView.view`, and `item["RowLayout"]` by a name worked
  out as the program runs. A file that gives one a value is refused
  in a build with Qt's type table and warned of in one without, naming the
  type that attaches it (`Layout.fillWidth`). A type written in QML still
  attaches what the type it is made from does.
- `item[name]` gives a component or a singleton of the project's by a name
  put together as the program runs, as on Qt, also where no text of the file
  spells it: one of the file's directory, of a directory or a module it
  imports, behind an import's name, or an inline one. `item` has to be an
  object as far as the file says (an `id`, `this`, `parent`, a property of an
  object type), and a build cut down to what the program uses keeps what such
  a file can name. Read off a `var` or a parameter the name is still
  undefined, and a warning now says so where the program has the component.
- A module registered with an empty list of types
  (`Engine::register_module`) is there to be imported. It registered nothing
  before, so a module that only brings another's types
  (`Engine::register_import`) was not found.
- A file, a state or an animation that gives a colour its `hsvHue`,
  `hsvSaturation`, `hsvValue`, `hslHue`, `hslSaturation` or `hslLightness`
  keeps the other two, as a script does and as on Qt. One out of range
  leaves no valid colour, where `Qt.hsva` and `Qt.hsla` bound it.
- A member of a font, a point or another value takes what a property of its
  type does while a program runs: `font.pixelSize` bound to `undefined`,
  `null`, a text that is no number, `{}` or NaN keeps the size it had, with
  a warning, where it used to become 0; 3.6 makes it 4, not 3, and a size
  of 0 or less is ignored. A script that gives a member a function gets an
  error, as on Qt, unless the value is its own or a `var`'s.
  `Value::with_member` gives `None` for a value
  the member does not take; `Engine::give_member` says why.
- A script that writes one member of a value (`label.font.italic = true`, or
  through an alias, a script file or a variable that holds the font) ends the
  binding of that member alone, as on Qt; it ended the bindings of all of
  them. `label.font.pixelSize = Qt.binding(…)` binds the member.
- `const p = (item.spot); p.x = 5` writes `item.spot`, as on Qt, and as
  `const p = item.spot` did: so do any parentheses, `satisfies` and casts to
  a value type around what a variable is given. They changed the variable
  alone.
- `rect.border === rect.border`: a script gets one object for a grouped or an
  attached property at every read, so it works as a key of a `Map` or a
  `WeakMap`.
- A grouped or an attached property is an object where one is asked for, as
  on Qt: `Connections { target: rect.border }`, `property QtObject held:
  item.anchors`, a list of objects, an animation's `target`, a `Binding`'s
  and a `PropertyChanges`', the parent of `createObject`. `held ===
  rect.border` is true, and `held` is null once the rectangle is gone. A
  property of another class refuses it, and any object, by the names of both
  classes (`Unable to assign QQuickPen to QQuickItem`), and a signal's
  parameter of another class is null, with a warning.
- A `string` takes the text of a `Date` or a `URL`, and a `url` takes a
  `URL`, but no longer any object with a `href`. A `Date`, a `URL` and a
  `RegExp` that a property refuses are named by class, as on Qt (`Cannot
  assign QDateTime to QPointF`).
- `createObject` and `incubateObject` convert an object given for a point, a
  size, a colour, a font or another value (`{ at: { x: 1, y: 2 } }`), as an
  assignment does; they refused every one. A quaternion is made of
  `{ scalar, x, y, z }` wherever such an object is given for one.
- Under `pragma ValueTypeBehavior: Addressable`, `"text" as int` and
  `Qt.point(1, 2) as size` make a value of the type or give null, with Qt's
  warning, and `v instanceof point` asks; under `Assertable` nothing is
  converted. They gave the value as it was.
- A file that says a behavior in two pragmas (`pragma ValueTypeBehavior: Copy`,
  then `pragma ValueTypeBehavior: Addressable`) is refused at the second, as on
  Qt; the first counted. Write one: `pragma ValueTypeBehavior: Copy,
  Addressable`.
- A tap is one only when it is let go over the item its `TapHandler` is in
  (or within the handler's `margin` of it), whatever the `gesturePolicy`.
  `DragThreshold`, the default, used to tap wherever it was let go within
  the drag distance. A button that is easier to hit than it looks sets a
  `margin`.
- A `TapHandler` takes no press while the item it is in, or one around it, is
  not enabled, as on Qt: the press goes to what lies beneath. It asked only
  for its own `enabled`. The `enabled` of a `MouseArea` it is in does not
  count.
- The popups of a `Window` that no host shows (off-screen, in a test) are
  over that window: it has an overlay of its own, as large as it is, where
  its popups used to be in the overlay of the window it was declared in,
  under it. `ljos::item::overlay` of an item in such a window answers the
  window's own, a centred popup is centred in it, and a press in another
  window leaves its popups open. A popup open in a `Window` that is not
  shown yet leaves the keyboard where it is, and has it once that window is
  shown; as it closes, nothing in that window gets the keyboard, as on Qt.
  `ljos_quick::focus::focus_within` gives an item the focus of one scope
  only. `ljos_quick`'s `LayerHooks` has `pointer`,
  called for every layer as the pointer is pressed or released.
- A `Window` that no host shows (off-screen, in a test) takes the keyboard
  however it is shown, as on Qt, and gives it back however it is hidden.
  Written to `visible`, it did neither: only `visibility`, `show()` and the
  like, and `hide()` and `close()` moved the keyboard. Of several windows
  hidden in any order, none that is hidden gets the keyboard back, and one
  that does not have it takes it from no other as it is hidden. A window in a
  `WindowContainer` takes it too, also when the container shows it, and
  keeps it as it is hidden; its `close()` does nothing and returns false.
- `ljos` has a tracked getter for each of the system's settings beside
  `reduced_motion`, `reduced_transparency` and `color_scheme`: `contrast`,
  `font_scale`, `screen_reader_active`, `show_borders`, `liquid_glass`,
  `glass_look`, `glass_tint`, `sidebar_size` and `accent_color`. A binding,
  an effect or a native type that read `system_prefs(engine).font_scale`,
  which is not tracked, asks `ljos::font_scale(engine)` and follows it.
- `section.property`, a DelegateChooser's `role` and a ComboBox's `textRole`
  and `valueRole` read a row the same way, whatever the row is: a JavaScript
  object's own fields, a value type's members, `modelData`. Sections now
  group the rows of a JavaScript array, a field an object only inherits is
  no role, and a point, size or rectangle has no text. A Rust view reads a
  role with `Engine::row_role` and its text with `Engine::role_text`.
- The text of a role that is not a text is Qt's in those views: a Date is
  `2020-01-02T03:04:05.000`, a `real` takes the shorter of `1e+06` and
  `1000000`, and what is not a number is `nan`. A ComboBox with no
  `textRole` shows the one field of an object that has one.
- A `TableView` starts where its `contentY` says. It started at its first row
  whenever that place was below it.
- A `TableView` or `TreeView` without a delegate follows its model: `rows` and
  `columns` change with it, also for a view synced to it. They stayed as they
  were when the view was made.
- A `TableView` whose `syncView` leads back to it, through other tables or at
  once, says so in a warning with its place, as on Qt. The tables stay synced.
- A `TableView` hides a row whose height is given as 0, by its
  `rowHeightProvider`, `setRowHeight` or the view it is synced to, as on Qt:
  the row gets no delegates and does not count in the average that stands
  for the rows not measured yet.
- A hidden row or column of a `TableView` takes no `rowSpacing` or
  `columnSpacing`, in a view synced to it as well, as on Qt. Where all of them
  are hidden after the view showed cells, the first one stays, 0 large.
- A `TableView` gives no cells to a row that begins exactly where its sight
  ends, as on Qt: `bottomRow` was one more where the rows filled the view to
  the pixel. A view that never had a cell to show is 50 by 50 in
  `contentWidth` and `contentHeight` whatever its size providers say, and one
  that had cells and loses its width or height keeps one column or row.
  `isRowLoaded()` and `rowHeight()` answer for a row whose first column is
  out of sight too.
- A cell of a `TableView` whose delegate cannot be made, or for which a
  `DelegateChooser` has no choice, is as large as one without a size, 50 by 50,
  as on Qt. It hid the column where it was in the first row. A table that has
  no delegate has no row or column in sight and is 0 by 0, also when its size
  providers give sizes. A view synced to it shows its own delegates, in the
  sizes those providers give or in the delegates' own.
- A `TableView` or `TreeView` that reuses its delegates makes, with its first
  cells, those of the next row and the next column and keeps them pooled, as
  on Qt, so the first row that scrolls in needs no new delegate. Turning
  `reuseItems` off destroys what is pooled.
- A `TableView` asks its `columnWidthProvider` for the columns up to the end of
  its sight and not for every column in every pass. It keeps what it was told
  until `forceLayout()`, as on Qt: call that when the function gives other
  widths. It also asks again when it is given another function or an explicit
  column width, and when rows or columns come, go or move. The columns it
  was not told of count in `contentWidth` as wide as the average of the others,
  so that grows more exact as the view moves. A header synced to a table
  without rows and without a provider is laid out by its own cells; it was
  empty.
- A `TableView` and a `TreeView` emit `layoutChanged`, as on Qt: once for all
  that changed since the last frame, however many rows were appended, and at
  once for `forceLayout()` and for a scroll that brings a row or column in or
  takes one out. It was never emitted. `forceLayout()` in a handler of it does
  nothing but warn.
- A view or a `Repeater` whose delegate is no `Item` says so once, with the
  place of that delegate, and not once for each row. It has no item for such a
  row: `itemAt()`, `itemAtIndex()` and `itemAtCell()` return null, `itemAdded`
  passes null and `itemRemoved` is not emitted, as on Qt. A `TableView` no
  longer tries to place it, which logged a warning for each cell.
- A `list<Item>` declared in QML holds Items and `null`, as on Qt. A script
  that puts an object of another type into it gets `null` there and a warning
  (`Cannot append QQmlTimer(…) to a QML list of QQuickItem*`), `push`,
  `unshift`, `splice` and `fill` throw when they are given what is no object,
  and an entry of an assigned array that is no object is `null`. In a `.qml`
  file `l = null` is a list of one `null`, not an empty one: write `l = []`.
- A property, function or signal a file declares hides a base type's member
  of its name whatever kind that is, so `property string clear` on a
  TextField reads as the property. A tool that looks a name up as a script
  does asks `MetaObject::member`.
- The list hooks of a `ljos_engine::PropertyInfo` are read by methods of the
  same names (`list_append()`, `list_insert()`, `list_remove()`,
  `list_field()`, `holds_in()`), no longer as fields: a property that is no
  list keeps no room for them.
- A type registered with `module!` is described when it is first looked up,
  not when it is registered, so a program keeps no description of the types it
  does not use. `ModuleDef::types` holds `ljos_engine::NativeType`s
  (`NativeType::of::<T>()`), `LjosType` has the type's `TYPE_NAME`, and
  `Engine::register_open_body` takes the type as a parameter
  (`register_open_body::<T>()`).
- A question about a type no longer links the type: a program that asks
  whether an object is a `MenuBar` and has none leaves the `MenuBar` out.
  `Engine::is::<T>()` and `MetaObject::is::<T>()` ask by the Rust type, which
  `LjosType::NATIVE` (a `ljos_engine::TypeKey`) names. `Prop::new` and
  `Engine::emit_typed` take that in place of the type's description.
- `CountingAlloc` counts what the compute pool keeps for a waiting job, and
  for a `when_room` that waits, as the runtime's. It was the app's where the
  app's scope was open. What the job itself holds is still its maker's.
- A `Binding` and a `PropertyChanges` inside a `Component` may name an object
  of the component around it by its id (`Binding { label.text: … }`,
  `PropertyChanges { label.text: … }`), as on Qt. What they gave it was
  dropped without a word.
- An alias may go through an object that a property holds, as on Qt:
  `property alias open: panel.sub.open`. It reaches the object `sub` holds,
  whether the file that declares `sub` gives it, the file that uses the
  component, a binding or a script. It was joined to nothing, with a
  warning, unless the object was there before the file gave any. A binding
  that reads the alias follows it to an object that takes the first one's
  place. While `sub` is null the alias reads `undefined`, and a write to it
  is an error.
- A file goes on reading and writing the properties it declares when a file
  made from it declares one of the same name: `p`, `id.p`, `this.p`,
  `onPChanged`, and what a state, a Binding or an animation written in the
  base file names. The derived file and everyone else have the derived one.
  Before, adding a property to a derived file could change what its base
  file computed. A native type that takes the name of another object's
  property asks `Engine::property_index_for`.
- A `Binding` takes one member of a value (`property: "font.pixelSize"`, or
  `label.font.pixelSize: …` in it), a path through an object a property holds
  (`sub.width`) and an alias of a member. A state that changes one member
  leaves the others alone too: they go on following what they are bound to,
  and keep what a script gives them.
- A `Binding` whose `value` is `undefined` gives a `bool` false and a `real`
  NaN, one whose `value` is null leaves an `int` as it is, and a `url` leaves a
  `bool` or a `real`, as on Qt; a member (`font.bold`) converts as a whole
  property does.
- A binding edited while a state or a `Binding` with a `when` holds the
  property no longer takes the place of the value it holds, and is what the
  property has once that lets go. The edit was shown at once and gone when
  the state was left. A value taken out of the file meanwhile is gone too.
  An edited binding that fails leaves the property what it had of its own,
  not the state's value.
- A group of a palette (`palette.active: other.palette.active`) taken out of
  the file by an edit goes with all it gave, whether or not a state holds a
  colour of the palette. Colours stayed behind, and what the file gives
  beside the group (`palette.button`) was lost.
- A value a state gives that the property cannot take (`PropertyChanges {
  target: item; opacity: "x" }`) leaves it as it is, as on Qt, where a `real`
  became NaN. An object of a script's given to a point, a size, a rectangle
  or a vector (`area = { x: 1, y: 2 }`) is read for its fields.
- `destroy()` throws `Invalid attempt to destroy() an indestructible
  object` for what a script does not own: the root of a file, a Loader's
  `item`, a view's delegates, `Qt.application`. Before, it destroyed them.
- `Qt` has `url`, `md5`, `escapeHtml`, `exit`, `enumStringToValue`,
  `enumValueToString` and `enumValueToStrings`.
- A repeating `Timer` whose `interval` is 0 no longer triggers every
  millisecond: as in Qt, there is no time between its runs, so there are
  none but the one `triggeredOnStart` asks for. A program that counted on
  it gives the timer an interval, or starts a single-shot one again from
  its handler.
- A `model` that follows its own rows (`Repeater { model: count + 1 }`), or
  that is bound to a property which a handler changes while they are made
  (`onCountChanged`, `onItemAdded`, a delegate's `Component.onCompleted`),
  is a binding loop, as on Qt: it is reported and the model keeps its
  value. So is a Loader that its own item turns off
  (`active: item === null`). Before, the rows grew until the program hung,
  or to where the handler stopped. A handler that adds rows adds them to a
  `ListModel`, or later (`Qt.callLater`).
- A loop that a handler closes over a chain of bindings (`b: a`, `a: n + 1`,
  `onBChanged: n = b`) ends at the binding the handler's change comes back
  to first, as on Qt, and is reported by its name. Before, only the
  handler's own property was held: the others went round once more, and the
  chain ended with two values that do not agree.
- `ljos_engine`: `ModelSeen::fresh` gives a `Fresh`, which says whether the
  model is another one, and no longer a `bool`. A view makes the delegates
  in `Fresh::remake`. `ljos_reactive`: `Diagnostic::RerunLimit` has
  `changed`, the sources that kept running the node.
- A `model` whose binding reads the view's own count is reported as a
  binding loop also when the rows settle at once (`model: count`,
  `model: Math.max(count, 2)`), as on Qt: in a Repeater, Repeater3D,
  ListView, GridView, ComboBox and SearchField. The rows are the same as
  before. Keep the number of rows in a property of its own.
- `ljos_engine`: `Engine::list_push`, and a write of a whole list with
  `write_internal` or `write_derived`, no longer put an item in the
  `children` of one that is not its visual parent. A push is refused with
  `EngineError::NotPlaced`, a whole write leaves such entries out. Use
  `list_append` or `list_assign`, which place the item as QML's
  `children.push()` does. A type of its own with such a list marks it
  `#[ljos(placed)]`. An override layer (`push_override`) on a list with an
  append hook is refused with `EngineError::HeldList`: use `cover_list`.
- `Qt` is an object, as in Qt: it has `objectName`, `objectNameChanged` and
  `uiLanguageChanged`, `String(Qt)` names it and `Qt.isQtObject(Qt)` is
  true. `Qt.include()` throws and says to import the file.
- An object lists its members: `Object.keys(item)`, `Object.entries`,
  `Object.hasOwn`, `for…in`, `in` and a spread give the properties, signals
  and methods its types declare, as `hasOwnProperty` already told, and a
  group (`anchors`, `border`) and an attached object give theirs. Before,
  they gave nothing, so code that copied `{ ...item }` got an empty object
  and now gets the members. Listing them reads none of them.
- A handler of what an attached property holds runs:
  `ScrollBar.vertical.onPositionChanged`, `ScrollBar.vertical { … }` and
  `ToolTip.toolTip.onTextChanged` were told of as properties that do not
  exist. A member given through a property that holds no object says
  `Cannot set properties on view as it is null`, as Qt does. (#1966)
- An attached property nothing has set reads as in Qt 6.11.2.
  `ApplicationWindow` attaches its window, its bars, its content item and
  `activeFocusControl`, and all are null outside of one; `StackLayout`
  attaches `index`, `isCurrentItem` and `layout`, and `ljos migrate` makes
  them `Pages`' own; `Material` has every colour and size the style draws
  with, and `Material.touchTarget` and `Material.textFieldHeight` are 44 in
  the dense variant (they were 40 and 48). `Material.shade()` steps a colour
  that is not a predefined one as Qt does, from shade 200 in the dark theme.
  `Drag.imageSourceSize` is -1 by -1 and `Drag.mimeData` an empty object;
  `DelegateModel.itemsIndex` is -1 on an item of no model, and the row in
  every delegate of a `ListView`, `GridView`, `PathView`, `Repeater` or
  `Instantiator` and in what is written inside one, with or without a
  `DelegateModel`: `drag.source.DelegateModel.itemsIndex` in a drop is the
  row that was dragged (it was 0 for every row of a plain view).
  A delegate that is held after its row left the model goes on saying where
  the row was as rows before it come and go, and one that `reuseItems` uses
  again says its new row in `onReused`.
  `Layout.useDefaultSizePolicy` and `EnterKey.type`, which `Ljos.Ui` has too,
  are kept and read back. (#1967)
- A binding on `Drag.active` starts the next drag after `Drag.drop()`,
  `cancel()` or `start()`, which used to end it, and `Drag.active` is
  already right in a `DropArea`'s `entered`, `exited` and `dropped`. (#1967)
- No row of a `ListView`, `GridView` or `PathView` is the current one while
  its `Component.onCompleted` runs, as on Qt: `onIsCurrentItemChanged` tells
  the first current row afterwards. (#1967)
- `Qt.isQtObject` is true for QML's own objects only, not for a script's
  object with a `destroy` of its own, and `anchors.toString()` names the
  group's type.
- A `real` that goes to a string property is written as Qt writes it, the
  shorter of `1e+06` and `1000000`, however it gets there: a binding, a
  script, an alias, a model's role, code compiled ahead of time. A number a
  script holds as a whole number keeps its digits, and a `string` parameter
  of a function, method or signal takes JavaScript's text, as in Qt.
- Code compiled ahead of time runs as a script where a function or a handler
  reads a property its own write or emit may have changed. It threw when it
  came to an operation it does not have after that.
- `ListModel` and `SortFilterProxyModel` have the functions of Qt's item
  models: `data`, `setData`, `match`, `rowCount`, `columnCount`, `hasIndex`,
  `hasChildren`, `sibling`, `parent` and `flags`, and the proxy `index`,
  `mapToSource` and `mapFromSource`. A role may be given by its name, which
  Qt takes for the first role.
- `DelegateModelGroup.get(index)` gives a handle to an item of a
  `DelegateModel`: its `model`, its groups and its place in each, also to
  write. In a delegate of a filtered `DelegateModel`, `index` is the row in
  the model, as in Qt, where it was the place among the rows shown. The rows
  of a `ComboBox` and a `SearchField` have the `DelegateModel` attached
  values too.
- `ComboBox.find` takes `Qt.MatchRegularExpression`, and sets of characters
  (`[a-c]`) in a wildcard pattern.
- A `SortFilterProxyModel` sorts and filters rows that are values: an array
  of objects, of texts or of numbers. Its `sourceModel` is its `model` by
  another name also when the object is made with it.
- A delegate outside a table has `model.row` and `model.column`, as in Qt,
  and may require `row` and `column`. A role of the name goes first. In a
  file of Qt's API a member of the name of a row that is an object does
  not: read it through `modelData`. Writing `index`, `model.index` or
  `model.model` throws, as in Qt, where it did nothing.
- A ComboBox whose `valueRole` is `modelData` gives the one field of a row
  that has one, as its `textRole` does.
- A font without an x, as one of symbols, is measured by its own numbers in
  `FontMetrics`, and a line of `Text`, `TextInput` or `TextEdit` is at least
  as tall as the font it asks for, as on Qt. An empty text in an icon font
  may have another height than before.
- `Text.fontInfo` tells the font a text is shown in, and `ljos check` types
  a bare `toString()` in a Ljós file.
- `ljos check` knows what a method of Ljós's types gives when it is a colour,
  a point or another value type (`item.mapToGlobal(0, 0).x`), and what a
  function of a type written in QML is written to give
  (`fill: Theme.mix(a, b, 0.5)`). Each was `unknown`, so a file had to narrow
  it. A member such a value lacks, and a colour given to a number, are now
  refused.
- A `FontLoader` has its font as soon as its `source` is written, before the
  declaration is complete, as on Qt, so a `TextInput` or `TextEdit` beside it
  has its size in `Component.onCompleted` (#2124).
- A font that a `FontLoader` brings after the text that names it is in
  `TextMetrics` and `FontMetrics`, and in what is bound to them; they kept
  the numbers of the font there was before. A window at rest lays its texts
  out in it at once, where it waited for something else to change.
- `Qt.exit(code)` and `App.exit(code)` end the application with a code.
  `run`, `run_headless` and `App`'s `run` methods return it as an `Exit`
  where they returned `()`: a `main` that ends with one of them returns
  `Result<ljos::Exit, ljos::ShellError>`, and the process ends with the
  code. `ljos run` ends with it too. A shell of your own reads
  `Engine::exit_code` where it reads `quit_requested`.
- `Component.onDestruction` runs when the application ends, for the root and
  what it owns and then for the singletons, as in Qt. What it changes in a
  `Settings` is written. `WindowSystem::ending` takes the roots a shell
  shows.
- The network client, the validator's regular expressions and the
  Markdown reader are features now (`network`, `regex`, `markdown`), so
  that a shaken build links them only when its QML reaches them
  (docs/research/14-tree-shaking.md, S5). `ljos`'s `standard` turns all
  three on, as do `ljos_shell`'s defaults, so a program on either with its
  defaults changes nothing. A program that builds `ljos_shell` with
  `default-features = false` adds `"network"` to fetch `http:` and
  `https:` addresses, and `"regex"` and `"markdown"` for patterns and
  Markdown. A program that depends on `ljos_quick` directly adds
  `features = ["regex", "markdown"]`: neither is a default of that crate
  any more. Without them a request fails naming `--with network`, a
  `RegularExpressionValidator` accepts everything and Markdown is shown as
  plain text, each with a warning that names its feature.
- A program with no control links no control where it reads `Application`,
  `Screen` or a window's properties, or uses `Ljos.Design`'s motion, which
  reads `Application`. Those types are a part of their own now
  (`controls::WINDOW`) that every program has, so `App` and
  `Qt.application` are there without the controls too. The system's menus
  are another (`controls::PLATFORM_MENUS`), linked when they are used. A
  program that registers parts by name in place of the `modules.rs` its
  build writes adds `controls::WINDOW` when it leaves the controls out.
  `ljos check --reaches` says which parts a build links and what asked for
  each, as `ljos bundle --list-parts` does, and `bundle` always names a
  large part linked for one of its types.
- `ljos`: what draws a window beside the processor is now two features, `gl`
  and `wgpu`, both on by default. A program that builds `ljos` (or
  `ljos_dylib`) with `default-features = false` and `features = ["shell"]`
  adds `"gl"` on Linux, else the processor draws its windows: all but a
  `ShaderEffect`'s own program and 3D views. `quick3d` brings `wgpu`, and
  macOS, iOS, Windows and Android draw with wgpu whatever the features say.
  A Linux program `ljos bundle` builds no longer carries wgpu, unless it
  has 3D views, its users change it, or it asks for it (`--with wgpu`): where
  GL cannot be had the processor draws its windows, and the log says so.
  `bundle --no-gpu` leaves GL out too, refuses a program that needs a GPU
  at the line that does, and warns of a window that can be seen through,
  which the processor draws over black. `ljos::build`'s `pack_reached` refuses
  such a program too.
- `ljos bundle`: the machine a program is built for is the one cargo's
  settings name (`build.target`) where `--target` names none. Settings that
  name more than one ask for `--target`.
- `ljos bundle`, `ljos check --reaches`: a `match` is read arm by arm. A
  program whose picture a `match` chooses links the readers its arms name,
  and no longer every reader there is.
- `ljos`: X11 and the title bar a program draws itself, where the Wayland
  compositor draws none, are now two features, `x11` and `title-bar`, both on
  by default. A program that builds `ljos` (or `ljos_dylib`) with
  `default-features = false` adds `"x11", "title-bar"` on Linux to keep them:
  without `x11` it opens its windows on Wayland alone, and says so where there
  is only X11; without `title-bar` its windows have a plain frame there that
  shows no title. `ljos bundle` keeps both, and `--no-x11` and
  `--no-title-bar` leave each out.
- `ljos new counter` starts an application: a directory with a window, a
  test and a `Cargo.toml` that `ljos run`, `ljos test` and `ljos bundle`
  take as it is. `ljos run` takes a directory too, and runs the `Main` of
  the one you are in without one; `ljos check` checks it.
- `ljos bundle DIR` builds a directory of QML into one program, in any
  directory and with no checkout of Ljós: an application that copied
  `examples/packed-app`, or was built with `mise run bundle` in a checkout,
  needs neither. The program is built with the Ljós that `ljos` was built
  from. `mise run bundle` takes the same options as before.
- A set `ljos bundle --dylib` lays out has a module library each for
  the XML list model, the JSON model, local storage, the folder list, the
  timeline and positioning (`lib/ljos/libljos_xml.so` and the rest), when its
  QML imports them, as it had for Lottie. The runtime loads one when a file
  imports it, and the program no longer links it. `lib/ljos/modules.json`
  names the types a library adds to a module of the runtime's (`"types":
  ["Ljos.Models.JsonListModel"]`): that library loads when the first object
  of the type is made. Lottie's is found as `Ljos.Lottie` too.
  A script that reads such a type by a name it works out
  (`this["Json" + "ListModel"]`) loads it too, and one that needs a library
  the set lacks says which in the log.
- The inspector tool `app_modules` lists in `loadable` the libraries the
  program could still load, each with its name, modules, types, capabilities
  and file. It listed module names, which does not tell several libraries of
  one module apart.
- `ljos bundle` compiles Ljós once for all your applications, in
  `ljos/bundle/` of your cache directory, and no longer in each one's
  `target/ljos/`, which you can delete. A target directory your cargo
  settings name is used as before.
- `ljos bundle --profile trial` builds a program to try on the way: about a
  third larger than the one that ships, and after a change to the application
  built in seconds, where the default profile takes minutes. The first such
  build compiles the toolkit once for it. A build with the default profile
  names it.
- `ljos bundle` builds a program that imports scripts without the JavaScript
  engine when the build can write them as Rust, with the bindings the compiler
  does not lower. A program that changes a variable or a record of a script
  keeps the engine. An update carries no Rust: a program built this way
  refuses one whose own files import a script, so give `--js` to a program
  that will be sent one. With `--update-key` it keeps the engine for its own
  scripts. A program with a build script of its own gets the Rust in its
  `modules.rs` when it calls `Options::without_js` and shakes.
- Code that writes to an object through a constant (`const it = held;
  it.width = 3`) runs without the JavaScript engine when `held` is an id or a
  property declared to hold an object.
- A program that writes to a member of a record or of a value (`state.count = 3`
  on a `var`, `area.x = 1` on a `rect`) is no longer built without the
  JavaScript engine, where the write was lost. A member of an untyped parameter
  may be either, so it keeps the engine too: `function widen(it: Item)` does
  not.
- The `panel` tier is built: the program a microcontroller runs, on a Linux
  machine with a screen and no window system. `ljos_panel::Panel` shows it on
  DRM or a framebuffer and hears touch screens, keys and knobs
  (`examples/smartwatch/panel`). `ljos bundle --tier panel` makes one from a
  directory (`ljos new --tier panel` starts one), and
  `ljos::build::Device` from a build script, with
  `tier = "panel"` in the manifest. A panic aborts a bundled one.
- `ljos run --tier device` and `--tier panel` show such a program in a window,
  for its author, drawn as the device draws it.
- `ljos_bare`: `Display::shown` tells a display that a frame is whole, and
  `Host::run_while` runs the loop until its caller has had enough. A display
  written before needs no change.
- `ljos_bare`: a button's number (`ButtonEvent::Press` and `Release`) is a
  `u16`, so that a key of a Linux machine keeps its whole code. An adapter
  that has its numbers as `u8` gives them with `.into()`.
- `ljos`: the standard modules (QtQml, QtQuick, QtQuick.Controls and its
  styles) are now the facade's `standard` feature, on by default and
  implied by `dev`, `dev-qml`, `user-qml` and `mcp`. A program that builds
  `ljos` with `default-features = false` and `features = ["shell"]` adds
  `"standard"`, unless it registers the `modules.rs` its build script writes
  (`ljos::build`, docs/research/14-tree-shaking.md). Without either, the
  shell registers no standard module, and the program says so when it
  starts (`warning: no standard module is registered`, in the app's log).
- The compiler is there once in a program that links it, whatever gives it its
  types; the `ljos` command held it eight times over, and is 13 MB smaller with
  one. What took a type parameter for that takes `impl Into<AnyOracle>` (an
  `EngineOracle`, a `QtTypeOracle`, or your own `TypeOracle` through
  `AnyOracle::new`), and `Project`, `ReloadSession`, `Reloader` and `Roots`
  have none. `ljos::dev::EngineType` is `AnyType`: a type of your own is
  `AnyType::Native(index)`, one of the table `AnyType::Qt(ty)`.
- A program for a microcontroller is built by one call,
  `ljos::build::Device::of_package(…).compile_dirs(…)`, in place of a build
  script that calls the compiler and the glyph baker itself
  (`examples/smartwatch/device`). Its manifest sets the tier:
  `tier = "device"` under `[package.metadata.ljos]`.
