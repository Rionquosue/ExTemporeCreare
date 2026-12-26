# Classes

Index of the project's own classes and types, by file. Copied VectorCraft code is not listed.

## engine/crates/etcfile (`.etc` project files)

- `src/lib.rs`: crate root. Constants `EXTENSION`, `MIME`, `FORMAT`, `FORMAT_VERSION`, entry names, `REFERENCE_BOARDS_KEY`, `EXPORT_KEY`; `is_native_ext`, `is_native_name`.
- `src/error.rs`: `EtcError`, the read and write errors (`NotEtc`, `TooNew`, `BadAsset`, `TooBig`, `Zip`, `Encode`).
- `src/save.rs`: `SaveOptions` (how a document is written); `save`, `save_file`, `save_with`, `save_to`, `ensure_project_id`, `new_project_id`, `sha256_hex`.
- `src/load.rs`: `EtcFile` (a file read), `FileInfo` (`formatVersion`, `projectId`); `load`, `load_file`, `load_file_capped`, `validate`, `sniff`, `project_json`, `thumbnail`, `merged_image`.
- `src/manifest.rs`: `project.json` types: `Head` (written; `referenceBoards`, `export`), `Identity` and `Project` (read), `Assets`, `AssetRef`, `ProfileRef`, `Region`; `canvas`, `artboard_bounds`, `project_json`, `version_parts`, `is_newer`.
- `src/stack.rs`: `stack_xml`, the ORA-style `stack.xml` projection.
- `src/zipwrite.rs`: `ZipWriter` and `Method` (`Stored`, `Deflate`): writes ZIP archives with ZIP64 when needed.
- `src/zipread.rs`: `ZipArchive`, `Entry`, `ZipError`: reads and checks ZIP archives; `safe_name`.
- `src/atomic.rs`: `write_atomic`, `write_atomic_with`, `write_new_with`, `sync_file`, `read_only_location`.
- `src/base64.rs`: `encode`, `decode`, `decoded_len`.
- `src/brushart.rs`: `with_brush_art`, `placed_as_groups`.
- `src/etcr.rs`: reference boards (`.etcr`): `Board` (`new`, `image`, `image_mut`, `problem`), `BoardImage`, `Source` (with `assetPath` for an image embedded in the board), `Transform` (with `flipX`, `flipY`), `Crop`, `Viewport` (with `rotationDegrees`); `LINKED_KIND`, `EMBEDDED_KIND`, `ASSET_FOLDER`; `is_asset_path`, `board_assets`, `read_board`, `write_board`, `sniff_board`, `board_thumbnail`.
- `src/boardlinks.rs`: board image links on a file system: `LinkStatus` (`Found`, `Changed`, `Uri`, `Missing`); `link_statuses`, `status`, `relink`, `find_missing`.

## engine/crates/brush (additions)

- `src/lib.rs`: `NibShape` (`Ellipse`, `Rectangle`), the Calligraphic brush's new `shape` field.
- `src/calli.rs`: `NibSpec` (shape, angle, roundness, size at one point), `nib_sweep` (the area a nib covers along a polyline), `cone_nib` (where a pencil cone meets the paper as the pen leans), `CONE_ANGLES`; `Nib::shaped` (rectangle support). The Calligraphic brush's new `cone` field draws the cone nib along the stroke's recorded tilt and bearing.

## engine/crates/effects (additions)

- `src/style.rs`: Photoshop-style layer styles from the silhouette: `LayerStyle` (`Stroke`, `ColorOverlay`, `GradientOverlay`, `BevelEmboss`; `parse`, `outset`, `paint`), `StrokePosition`, `BevelStyle`, `distance` (Euclidean distance transform), `STYLE_EFFECTS`; `RasterFx::Style` carries one.
- `src/pixel/pencil.rs`: `stylize.pencilGrain` (`PixelFx::PencilGrain`): the paper's tooth, fixed to the canvas, evaluated at the view's resolution: `grain_at`, `pencil_grain`.

## engine/crates/engine (run-time presets, export slices)

- `src/cmd/exportslices.rs`: export slices and grid as document data (`Document::extra["export"]`): `export.slice.list`, `export.slice.add`, `export.slice.update`, `export.slice.delete`, `export.slice.duplicate`, `export.grid.set`; `EXPORT_KEY`, `SLICE_FORMATS`, `DEFAULT_GRID_SPACING`.
- `src/cmd/layerfill.rs`: `layer.setFill` (Photoshop's Fill: content opacity apart from the styles, `NodeExtras::fill_opacity`).
- `src/cmd/layermask.rs`: Photoshop-style layer masks on the node's opacity mask: `layer.mask.add` (reveal, hide, selection), `layer.mask.fromSelection`, `layer.mask.invert`, `layer.mask.setEnabled`, `layer.mask.delete`, `layer.mask.info`; painting through `transparency.editOpacityMask`.
- `src/cmd/texturelayer.rs`: texture layers: `texture.new` (a locked rectangle over the canvas filled with the image as a live pattern, `NodeExtras::texture` = `TextureSpec`), `texture.set` (scale); `INFINITE_EXTENT`, `TEXTURE_KEY_PREFIX`, `MAX_TEXTURE_BYTES`.
- `src/cmd/filterlayer.rs`: filter layers: `filter.list` (the pixel filters), `filter.new` (an empty folder with `NodeExtras::filter` = `FilterSpec`), `filter.set`; the renderer draws the page in passes at them (`renderer.rs`: `filter_passes`, `apply_filter_layer`, `draw_art`).
- `src/cmd/rasterpaint.rs`: raster painting into splotches (image objects keyed `paint-block-…`, the view's frame plus a buffer, at the zoom's resolution): `begin` (pen down: splotch reused, locked or new), `Stroke` (`frame`, `add`, `layer_pixels`, `finish`; ink: `place`, `walk_to`, `settle_tail`, `alphas`), `Sample` (a pen sample with time and tilt), `Dab`, `Tip`, `AngleFrom`, `Decoded` (pixels kept between strokes), `points_of`, `block_of`, `paintable` (while a mask is edited, only what is in it), `added` (what the live layer shows: only what the stroke adds over the kept pixels), `take_drying`, `Drying` and `put_drying` (the kept ink dries on between strokes, a slice at a time), `beside` (what a row's thumbnail may show of the document beside the row), `cut_to_paint` (a document whose splotches are cut to their paint, for `contentBounds`), `paint.stroke` (a whole stroke); `BLOCK_KEY_PREFIX`, `MAX_SIDE`, `MAX_PIXELS`, `RESOLUTIONS`, `BUFFER_SHARE`, `ZOOM_TOLERANCE`, `DEFAULT_SAMPLE_MS`, `FAST_SPEED`, `BRISTLES`, `GRAIN_POINTS`, `TAPER_MIN`.
- `src/cmd/rasterpaint/bristle.rs`: the wet bristle strokes: `Wet` (the retained sheet), `Read` (a pen sample as read), `Held` (a sample waiting for the taper out), `Opening` (the stroke's first stretch, repainted as its speed and direction become known); `dry_ahead`, `take_changed` (only what looks different is sent); on `Stroke`: `add_wet`, `taper_in`, `hold`, `reopen`, `lay_tail`, `lay_held`; `pointed`, `OPENING_MS`, `OPENING_WIDTHS`, `BEHIND_MS`, `FEW_ROWS`.
- `src/cmd/rasterpaint/inkflow/grain.rs` holds `Grain`, the document-space fibre lookup and transport projection for each wet stroke.
- `src/cmd/rasterpaint/inkflow.rs`: wet ink on absorbent paper, Wang & Rokne's pressure-based diffusion model (`docs/inkmodel.md`): `InkParams`, `InkSim` (`reach`, `deposit`, `advance`, `settle`, `is_dry`, `record_wetted`, `transmittance`, `bounds`), `Wetted` (a splotch's paper memory), `STEPS_PER_MS`.
- `src/cmd/rasterpaint/inkmaps.rs`: the Brush's built-in ink images: `bristle_tip`, `paper_grain` (procedural, made once), `sample_tip`, `sample_grain`; `TIP_SIZE`, `GRAIN_SIZE`.
- `src/presets.rs`: built-in preset libraries read from `tools/Libraries/presets/<kind>/`. `Kind` (`Brushes`, `Symbols`, `Swatches`, `Gradients`, `Patterns`, `GraphicStyles`), `Entry` (one `index.json` row); `set_root`, `root`, `entries`, `entry`, `bytes`, `library`.

## engine/crates/ink-sim and doc (seeded paper)

- `ink-sim/src/paper.rs`: the procedural Xuan generator: `PaperParams` (`set`, `entries`, `clamped`), `PaperTile` (relief, surface, `limiter_max`, `floor`), `generate`, `display`, `slope`; `FLOOR_SIGMA_MIN`, `GRAIN_SIGMA_MIN`, `DMAX_MAX`, `LOW_PCT_MIN`. `BristleSettings` gains `length`, `stiffness`, `hold_ms`, `flare`, `dry_brush`, `reserve`, `film_ms` and `splatter`; `Sheet::hold_brush`, `Brush::hold`, `Sheet::throw` and `Sheet::drop` drive the lift and the flung ink.
- `ink-sim/src/profile.rs`: per-section timing: `Section` (`ALL`, `name`), `set_enabled`, `enabled`, `reset`, `Timer`, `time`, `Figures`, `report`.
- `engine/src/cmd/debugprofile.rs`: the `debug.profile` command (`specs`).
- `doc/src/paper.rs`: `PaperStock` (`ink`, `seeded`, `colour`, `dye`, `prepare`, `picture`, `surround`, `sheet`), `PaperInk` (the six ink values), `CustomPaper`, `Cut` (the part of a sheet the renderer asks for), `PaperSheet` (a stock's endless sheet for one seed: `relief`, `emboss_slope`), `scattered`; `EMBOSS_PAPER`, `EMBOSS_INK`.
- `ink-sim/src/water.rs`: a sheet's wet cells in tiles of 8 × 8, shared between copies of the sheet until one changes, and their tick, side by side on several threads with the same result for any number of them: `Water`, `Tile`, `Fibres`, `Rim`, `Job`, `Area`, `share` (work over items on the ink's threads). `Sheet` (`lib.rs`) gives `take_changed`, `wet_area`, `still`, `resume`, `clock`, `run_ahead`.
- `ink-sim/src/field.rs`: `Field` (the noise sheet without edges: `new`, `saved`, `block`, `far`), `Block`, `threads`; `BLOCK`, `FAR`.

## engine/crates/penreplay (`etc-penreplay`, development macro)

- `src/main.rs`: replays JSON pen strokes into a running emulator over its gRPC `streamInputEvent`: `Link` (one HTTP/2 stream: `open`, `send`, `close`), `pen_message`, `frame`, `header`, protobuf helpers `varint`, `field_varint`, `field_bytes`.

## engine/crates/bridge (interface layer, `libetcbridge.so`)

- `src/sessions.rs`: `Bridge` (one engine session, its pending save, the objects and document at the last press (`gesture_ids`, `gesture_doc`), `splotch_cache`, `marked_doc` and what each row's last thumbnail was made of (`thumbnails`)); `Live`: the Brush stroke being painted, under a lock of its own so the session answers other calls meanwhile; `create`, `destroy`, `with`, `with_stroke`: open sessions, and their strokes, by handle.
- `src/boards.rs`: reference boards as JSON: `new_board`, `read`, `write`, `links`, `relink_image`, `find`.
- `src/calls.rs`: `execute`, `pointer` (reports the objects a gesture added and whether it changed the document; a press on a folder, texture or filter layer is refused with the reason), `select_tool`, `tool_options`, `set_tool_option`, `state`, `overlays`, `mark`, `changed_since_mark` (whether the document changed between the two), `render`, `set_presets_root`: what the UI asks of the engine, answered as `{"ok"}` / `{"error"}` JSON.
- `src/convert.rs`: `view_info` (view state JSON → engine `ViewInfo`), `ui_request`, `ui_requests` (tool requests → JSON), `overlay_json`, `overlays_json` (tool overlays → JSON).
- `src/files.rs`: `PendingSave`; `open` (a copied file with its URI as path), `save` (write into temporary files, keep pending), `save_finish` (with the final URI a rename gave), `validate`.
- `src/jni_exports.rs`: the JNI functions of `EngineBridge`.
- `src/paint.rs`: the Brush tool's live strokes: `begin`, `add`, `step`, `pixels`, `end`, `cancel`; `dry`: the kept ink dries on between strokes.
- `src/documents.rs`: `new_document` (finite, or infinite with no artboards), `view`, `set_view` (the artwork camera saved with the document), `documents` (the open documents and which have unsaved changes), `set_history_budget` (the most memory undo steps may keep).
- `src/panels.rs`: `layers`: the Layers panel's rows (layers only: folder, raster, vector, texture, filter), topmost first; `thumbnail`: a row's art alone, square, on transparency; `fresh_thumbnail`: only when what it shows has changed (`Thumbnail`, `Shown`), drawn without holding the session.
- `src/colors.rs`: `paint_defaults`, `set_paint_defaults`: the primary (stroke) and alternate (fill) colours, without touching the selection.

## components/engine

- `EngineBridge.kt`: `com.extemporecreare.app.components.engine.EngineBridge`, one engine session for the UI: `execute`, `pointer`, `selectTool`, `toolOptions`, `setToolOption`, `state`, `overlays`, `newDocument`, `documents`, `view`, `setView`, `layers`, `thumbnail` (`THUMBNAIL_NONE`, `THUMBNAIL_MADE`, `THUMBNAIL_SAME`), `mark`, `changedSinceMark`, `paintDefaults`, `setPaintDefaults`, `paintBegin`, `paintAdd`, `paintPixels`, `paintStep`, `paintDry`, `paintEnd`, `paintCancel`, `render`, `openCopied`, `saveToTemp`, `saveFinish`, `close`; `renderBuffer`, `validate`, `setPresetsRoot`, `setImageBudget`, `trimImages`.
- `EngineFiles.kt`: `EngineFiles(context, engine)`: `open(uri)` and `save(uri, mode, options)` through content URIs, temporary files in `cacheDir/engine-files`, a check of each `.etc`, then the replace: renamed over the original where the provider allows (`replaceByRename`), else copied into the URI (`copyInto`).
- `EngineBoards.kt`: `EngineBoards(context)`: reference boards through content URIs: `newBoard`, `open`, `save`, `links`, `relink`, `findMissing`, `embeddedFolder`, `embeddedFile` (embedded images kept in `embeddedDir` while open); `EMBEDDED_KIND`, `ASSET_FOLDER`.
- `UriReplace.kt`: `UriReplace(context)`: puts finished files in place of content URIs (`replace`: rename over the original where the provider allows, else `copyInto`), `supports`, `displayName`.
- `EnginePresets.kt`: `EnginePresets.install(context)`: copies the bundled presets (assets `presets/`) into `filesDir/presets` when the app version changed and sets the engine's presets folder.

## components/color

- `ColorMath.kt`: `ColorMath` (`parse`, `hex`, `toHsv`, `fromHsv`, `mixPigment`): colour conversions and the mixing pad's provisional pigment-like mix.
- `ColorLibrary.kt`: `ColorLibrary` (`swatches`, `history`, `addSwatch`, `removeSwatch`, `used`): saved swatches and recent colours, app-wide.

## components/debug

- `DebugMode.kt`: `DebugMode` (`TAG`, `isOn`, `log`): debug mode switched from ADB with the `log.tag.ETCDebug` property, or on the Settings page (`switchedOn`).
- `Profiler.kt`: `Profiler` (`enabled`, `strokeLive`, `start`, `stop`, `reset`, `time`, `record`, `report`; `Stat`): app-side section timing and FrameMetrics phases.
- `ProfileReceiver.kt`: `ProfileReceiver` (`register`, `unregister`, `ACTION`, `PERMISSION`): the ADB broadcast that switches profiling and returns its figures.
- `PenReading.kt`: `PenReading` (`line`, `of`): what one pointer reported (tool type, pressure, tilt, orientation, hover distance, buttons, the tools' tilt).

## components/boards

- `ReferenceBoard.kt`: `ReferenceBoard(context)` (`board`, `uri`, `fileName`, `modified`, `pictures`; `images`, `isMissing`, `fileOf`, `isEmbedded`, `camera`, `setCamera`, `newBoard`, `open`, `save`, `saveIfChanged`, `checkpoint`, `restore`, `addImage`, `placeOf`, `cropOf`, `place`, `move`, `scale`, `rotate`, `flip`, `setCrop`, `embed`, `toFront`, `remove`, `relink`; `decode`): the open `.etcr` board, apart from the artwork document, with app-local recovery of its unsaved state and camera.
- `BoardGeometry.kt`: `BoardPoint`, `BoardCamera` (`toView`, `toBoard`, `navigated`), `ImagePlace` (`pivot`, `toBoard`, `toLocal`, `corners`, `contains`, `scaledAboutPivot`, `reframed`, `toJson`, `of`), `BoardCrop`: board camera and image placement maths.

## components/settings

- `AppSettings.kt`: `AppSettings(context)`: the global settings as Compose state kept in the preferences; the choices `FingerUse`, `PenButton`, `EraserEnd`, `TwistTurn`, `InterfaceSize`, `WorkspaceColour`, `CanvasQuality`.
- `PressureCurve.kt`: `PressureCurve(x, y)` (`apply`, `through`; `SOFT`, `EVEN`, `FIRM`): the pen's pressure curve through one point.

## components/storage

- `ChosenFolders.kt`: `ChosenFolders(context)` (`choose`, `document`, `name`, `usable`): the default save and export folders.
- `DeviceMemory.kt`: `DeviceMemory` (`total`, `share`, `images`): the device's memory.
- `TempFiles.kt`: `TempFiles` (`size`, `clear`): the app's cache folder.

## components/textures

- `TextureLibrary.kt`: `TextureLibrary(context)` (`Texture`; `list`, `preview`, `file`): the textures in `tools/Libraries/textures`, packaged as the `textures` assets.

## components/documents

- `RecentFiles.kt`: `RecentFiles` (`Recent`; `list`, `add`, `remove`, `clear`, `exists`, `thumbnail`): up to ten recent documents with persisted access and each `.etc`'s thumbnail.
- `PaperStocks.kt`: `PaperStocks` (`papers`, `backgrounds`): the built-in paper types for `document/PaperPicker.kt`. The engine holds their sheets and ink values in `engine/crates/doc/src/paper.rs` (`PaperStock`).
- `ColourSpace.kt`: `ColourSpace` (`label`, `mode`, `profile`; `ALL`, `of`): the colour spaces New Document offers.
- `CustomPaper.kt`: `CustomPaper` (`name`, `paper`, `ink`; `KEYS`, `inkOf`, `toJson`, `fromJson`, `saved`, `keep`): a paper type the user made, and their list on the device.
- `DocumentSettings.kt`: `DocumentSettings` (`toPixels`, `pixels`, `valid`, `toEngineJson`, `toJson`, `fromJson`, `defaults`, `keepDefaults`): a new document's settings and the reusable defaults.

## components/tools (shared by the dial tools)

- `CanvasTool.kt`: `CanvasTool`, a rotary dial tool: `name`, `activate`, `pointer`, `deactivate`.
- `EngineTool.kt`: `EngineTool<S>`, a dial tool built on an engine tool, with saved settings: `settings` (Compose state), `isActive`, `engineToolId`, `pushSettings`, `update`, `setOption`.
- `RasterStrokeTool.kt`: `RasterStrokeTool<S>`, the base of Brush and Ink Brush (`wetInk`, `strokeJson`; live raster strokes into splotches; engine `hand` chosen, no input): `LiveStroke`, `Frame`, `live`, `locked`, `setLocked`, `documentChanged` (another document: unlocked), `takeFrame`, `onFrame`, `tick` (what the worker reached), `passTime` (time for the wet ink), `wantsFrames`, `settle`, `drying` (all of a stroke's engine work runs in order on one worker thread, which hands back `Event`s; drawing never waits for it; between strokes `dryOn` lets the kept ink dry on there).
- `DragBox.kt`: `DragBox`, a rectangle a drag edits (`Grip`: `INSIDE`, `BOTTOM_RIGHT`; `gripAt`, `drag`, `snap`, `resizeAboutCentre`, `contains`, `copy`, `sameAs`; `of`, `reach`). Crop's canvas box and Export's slices.
- `EngineAnswer.kt`: `EngineAnswer`, one bridge answer parsed: `isOk`, `okObject`, `error`.
- `ToolPointer.kt`: `ToolPointer` (`Kind`: `DOWN`, `DRAG`, `UP`, `MOVE`; `tiltX`, `tiltY`, `rotation` from a stylus), a pointer event in document points: `toJson`.
- `ToolResult.kt`: `ToolResult` (`requests`, `created`, `error`, `changed`): `NONE`, `failed`, `failedOrNone`, `fromPointer`.
- `ToolSettings.kt`: `ToolSettings` (`toJson`); `NoToolSettings`.
- `ToolSettingsStore.kt`: `ToolSettingsStore(context)`: `load`, `save` per tool name.
- `ToolUndoGroup.kt`: `ToolUndoGroup`: `begin`, `end`, `isOpen` around `edit.undoGroup.begin` / `end`.
- `StrokeFinish.kt`: `StrokeFinish`: `featherRadius`, `apply` (stroke weight, Feather and further effects on created objects).
- `StrokeMode.kt`: `StrokeMode` (`PAINTBRUSH`, `BLOB`), how Marker and Pencil draw.
- `TipBrush.kt`: `TipBrush.use`: a stroke tool's tip as a document Calligraphic brush, set and made current.
- `StrokeGesture.kt`: `StrokeGesture(label)`: a stroke tool's gesture as one undo step, finished on release: `pointer`, `close`.
- `LivePath.kt`: `LivePath(width, erases)` (a stroke being drawn: `points`, `count`, `add`), `DrawsLive` (`livePath`), `LivePathRecorder` (`path`, `follow`, `clear`); Marker, Pencil and Eraser show their strokes live with it.

## tools (dial tools)

- `InkBrush/InkBrushTool.kt`: `InkBrushTool` (wet ink laid bristle by bristle on the document's paper type; `PAPER_GRAIN`); `InkBrush/InkBrushToolSettings.kt`: `InkBrushToolSettings`; `InkBrush/InkBrushPresets.kt`: `InkBrushPresets` (Wet, Dry, Standard from the `presets/ink-brushes` assets: `all`, `matching`), `Preset`.
- `Brush/BrushTool.kt`: `BrushTool` (the dry raster brush); `Brush/BrushToolSettings.kt`: `BrushToolSettings`.
- `Marker/MarkerTool.kt`: `MarkerTool` (engine `paintbrush` / `blobBrush`; was the Brush tool); `Marker/MarkerToolSettings.kt`: `MarkerTip` (`ROUND`, `OVAL`, `CHISEL`), `TipOrientation` (`FIXED`, `TILT`, `ROTATION`, falling back to tilt without barrel rotation), `MarkerToolSettings`. `MarkerTool.TIP_BRUSH` is the document Calligraphic brush that draws the Paintbrush's oval and chisel tips.
- `Pen/PenTool.kt`: `PenTool` (engine `pen`); `Pen/PenToolSettings.kt`: `PenToolSettings`.
- `Eraser/EraserTool.kt`: `EraserTool` (engine `eraser`); `Eraser/EraserToolSettings.kt`: `EraserToolSettings`.
- `Fill/FillTool.kt`: `FillTool` (engine `fillArea`; infinite-canvas failsafe `fillScreen`); `Fill/FillToolSettings.kt`: `FillToolSettings`.
- `Selection/SelectionTool.kt`: `SelectionTool` (engine `selection`).
- `Shapes/ShapesTool.kt`: `ShapesTool` (engine `rectangle`, `ellipse`, `polygon`, `star`, `lineSegment`); `Shapes/ShapesToolSettings.kt`: `ShapeKind`, `ShapesToolSettings`.
- `Crop/CropTool.kt`: `CropTool` (engine `cropImage` for one selected image; else a canvas box applied with `artboard.setProps`): `mode`, `canvasBox`, `apply`, `cancel`; `canvasIndex`; `Crop/CropMode.kt`: `CropMode` (`IMAGE`, `CANVAS`, `UNAVAILABLE`).
- `Export/ExportTool.kt`: `ExportTool` (slice editing; engine `hand` chosen, no input): `slices`, `selectedId`, `editing`, `revealDimensions`, `autoSlice`, `refresh`, `select`, `dimensionsShown`, `setAspect`, `setDimensions`, `setOutput`, `duplicate`, `delete`, `setGrid`; `Export/ExportSlice.kt`: `ExportSlice`, `ExportGrid`, `ExportSliceList`; `Export/ExportSliceCommands.kt`: `ExportSliceCommands` (`list`, `add`, `move`, `update`, `delete`, `duplicate`, `setGrid`); `Export/ExportSliceWriter.kt`: `ExportSliceWriter(context)` (`Region`, `regions(list, scope, selectedId, artboards)`, `write`); `Export/ExportScope.kt`: `ExportScope` (`AUTO_CONTENT`, `WHOLE_DOCUMENT`, `SELECTED_SLICE`, `ALL_SLICES`); `Export/ExportUnits.kt`: `ExportUnits` (`PX`, `IN`, `CM`, `MM`; `fromPx`, `toPx`). `ExportTool` also has `scope`, `chooseScope`.
- `Pencil/PencilTool.kt`: `PencilTool` (engine `paintbrush` / `blobBrush` with a cone or mechanical tip and `stylize.pencilGrain`); `Pencil/PencilToolSettings.kt`: `PencilTip` (`CONE`, `MECHANICAL`), `PencilToolSettings`.
- `Move/MoveTool.kt`: `MoveTool` (`object.move` per drag step in one undo group; engine `selection` chosen for its frame).

## interface (package `com.extemporecreare.app.ui`)

- `MainActivity.kt`: `MainActivity`, the app's activity: splash, Settings page or editor, the system pickers (Save As, Open, Locate, Export folder, default folders) and the New Document dialog; `showInterface` lays the interface out at the chosen size.
- `editor/EditorState.kt`: `EditorState`: Layers panel thumbnails (`thumbnail`, `refreshThumbnails`: made on a thread of their own when a row's art changed), screen (splash, Settings page or editor), global settings (`settings`, `folders`, `limitUndo`, `showDebug`), the Eraser lent to the pen's button or eraser end (`borrowEraser`, `returnEraser`), recent files, panel layout, engine session, dial tools, active tool, camera, `revision` (the document), `toolRevision` (tool, selection, boxes) and `strokeRevision` (raster strokes left or ended), colours, document URI, message, greyscale view, unsaved changes (`unsaved`, `savedAs`); `start`, `newDocument`, `home`, `backToDocument`, `forget`, `clearRecents`, `zoomBy`, `actualSize`, `setColor`, `stepTool`, `saveRecovery`, `chooseTool`, `pointer`, `undo`, `redo`, `flip`, `swapColors`, `run`, `save`, `open`, `exportTo`, `fitArtwork`, `viewJson`, `touched`, `tickTools`, `inkMoves`, `passTime`, `trimMemory`, `close`, `show`.
- `editor/PanelLayout.kt`: `PanelLayout` (`Place`, `places`, `place`, toggles, `toggleFocus`, `chooseHand`, `reset`): the panels' docks or floating positions and expanded states, kept in the preferences; focus mode.
- `editor/MovablePanel.kt`: `MovablePanel`: hold a panel's header and drag to move it; edge dock targets with a placement preview; kept inside the workspace.
- `document/NewDocumentDialog.kt`: `NewDocumentDialog` (Normal and Infinite tabs); `document/DocumentFields.kt`: `PickFace`, `PickField`, `NumberField`, `ColourField`; `document/DocumentPresets.kt`: `DOCUMENT_PRESETS`.
- `splash/SplashScreen.kt`: `SplashScreen`, `SplashActions`.
- `settings/SettingsScreen.kt`: `SettingsScreen` (the full-page Settings), `SettingsGroup`, `SettingsView`, `SettingsActions`; `settings/SettingsControls.kt`: `PageChoice`, `PageSlider`, `PageSwitch`, `PageAction`, `PageButton`, `PageLine`; `settings/PressureCurveSetting.kt`: `PressureCurveSetting` (curve and test pad); `settings/LicencesPage.kt`: `Licence`, `LICENCES`, `LicenceList`, `LicenceText`.
- `editor/EditorScreen.kt`: `EditorScreen` (the workspace layout), `EditorRequests` (pickers), `nearDial` (keeps a window opened near the rotary dial wholly in the workspace).
- `editor/ToolSettingsHost.kt`: `ToolSettingsHost`: the active tool's settings window.
- `canvas/Camera.kt`: `Camera` (centre, zoom, View Flip, rotation): `toDoc`, `toDocDirection`, `viewport`, `matrix`, `upright`, `screenTurn`, `toScreen`, `mirrored`, `panned`, `zoomedAbout`, `navigated`, `fit`, `turn`, `normalized`.
- `canvas/EditorCanvasView.kt`: `EditorCanvasView`: renders the document on a worker thread, draws the Brush's live stroke (`LiveTiles`: 256-pixel tiles), Crop box, Export slices and tool overlays; pen, its button and eraser end, one finger, two fingers and taps as the settings have them; `follow`, `refresh`; drawn again only when something shown changed (`moveInk` lets wet ink go on without drawing).
- `canvas/OverlayPainter.kt`: `OverlayPainter`: tool overlays and canvas boxes.
- `topbar/TopBar.kt`: `TopBar` (Menu, then Save, Undo, Redo as labelled pills, the greyscale view's contrast circle and the horizontal mirror; no branding), `BAR_HEIGHT`.
- `topbar/MainMenu.kt`: `MainMenu` (the window under the Menu button: categories on the left, the chosen one's entries on the right), `MenuCategory`, `MenuEntry`.
- `dial/RotaryDial.kt`: `RotaryDial`: the ring of tools turning beneath the 45° active sight, the active tool gold with a glow, a settings chevron beside it, an inner disc for the caller's controls; `DIAL_DIAMETER`, `INNER`.
- `dial/DialSizeSlider.kt`: `DialSizeSlider`: the dial's vertical size slider (knob drag, up and down chevrons).
- `dial/ColorControl.kt`: `ColorControl`: primary and alternate colours; tap swaps, double tap opens the colour workspace.
- `dial/ToolReadout.kt`: `ToolReadout`: the active tool's name and size, drag to adjust.
- `dial/DialGrip.kt`: `DialGrip` (hold and drag to move the dial; dragged to an edge it docks the dial there as a toolbar, dragged away from it the rotary dial returns), `edgeNear`, `DOCK_REACH`, `DialStepper` (step the dial by one tool).
- `dial/DialToolbar.kt`: `DialToolbar`: the dial docked to an edge as a toolbar (grip, colour control, tools; tap to choose, tap the active one for its settings); `TOOLBAR_REACH`.
- `dial/DialTools.kt`: `iconOf`, `sizeOf`, `setSize`.
- `panels/FloatingPanel.kt`: `FloatingPanel`: panel chrome with a header (title underlined in gold, count badge); collapsed, a pill with icon, title and count; `PANEL_RADIUS`.
- `panels/LayersPanel.kt`: `LayersPanel`, `LayersActions` (with `move`, `newTexture` opening the Texture library, `filters` and `newFilter` for the Filter menu), `LAYERS_WIDTH`, `LayersViewState` (scroll and collapsed folders kept while Export Settings shows), `dropAt`; `panels/LayerCard.kt`: `LayerCard` (modifier menu, typed Opacity and Fill with slider popovers, mask button and mask sublayer, drag grip), `LayerCardActions`, `CardDrag`, `DropHint`, `BLEND_GROUPS`, `CARD_TARGET`, `LAYER_STYLES`; `panels/MaskRow.kt`: `MaskButton`, `MaskRow`, `MaskActions`, `MaskContext` (a layer's mask as its sublayer and its quick operations).
- `common/ConfirmDialog.kt`: `Confirmation`, `ConfirmDialog`: ask before a destructive action; `Unsaved`, `UnsavedDialog`: Save, Discard or Cancel before a document is replaced.
- `common/FieldFocus.kt`: `FieldFocus`, `LocalFieldFocus`, `Modifier.leavesFields`, `Modifier.typedField`: a number typed is applied when anything else on the page is touched.
- `common/MenuOption.kt`: `MenuOption`: one choice in a dropdown, ticked when chosen.
- `panels/TextureLibraryPanel.kt`: `TextureLibraryPanel` (named preview tiles; tapping one inserts a texture layer); `panels/ReferenceBoardPanel.kt`: `ReferenceBoardPanel`, `BoardActions` (add, New, Open, Save, Relink, Embed, select, changed, picture); image menu Delete, Embed, Flip (Horizontal, Vertical), Crop.
- `board/BoardCanvas.kt`: `BoardCanvas`: the reference board's view through its own camera (two fingers: pan, zoom, rotate the view; one finger: move an image or pan; tap selects and shows corner handles: resize on a corner, rotate just outside; hold opens the image menu; crop mode; missing images as placeholders).
- `color/ColorWorkspace.kt`: `ColorPicker` (saturation/value square, hue bar, hex and R, G, B entry; New Document uses it too), `ColorWorkspace`: the picker, swatches, recent colours, mixing pad; `color/MixingPad.kt`: `MixingPad` (paint primary or alternate, sample, reset).
- `debug/DebugOverlay.kt`: `DebugOverlay`: debug mode's on-screen readout.
- `theme/EtcColors.kt`: `EtcColors`, the `uistandards.md` §3.1 colour tokens.
- `tools/ToolSettingsControls.kt`: `ToolSettingsWindow`, `SettingNote`, `SettingSlider`, `SettingChoice`, `SettingSwitch`, `SettingNumberField`, `SettingButton`, `formatNumber`: the controls of the tools' settings windows.
- `tools/Brush/BrushToolSettingsPanel.kt`: `BrushToolSettingsPanel` (hardness, spacing, flow, opacity, pressure sizing, Lock canvas; Dynamics, Tip, Grain, Ink).
- `tools/Marker/MarkerToolSettingsPanel.kt`: `MarkerToolSettingsPanel` (mode, hardness, tip shape, angle, thickness and what turns it, library brush dropdown).
- `tools/Pencil/PencilToolSettingsPanel.kt`: `PencilToolSettingsPanel` (mode, hardness, tip, cone sharpness, grain size and strength).
- `tools/Pen/PenToolSettingsPanel.kt`: `PenToolSettingsPanel` (hardness).
- `tools/Fill/FillToolSettingsPanel.kt`: `FillToolSettingsPanel` (tolerance).
- `tools/Shapes/ShapesToolSettingsPanel.kt`: `ShapesToolSettingsPanel` (shape, sides, points).
- `tools/Crop/CropToolSettingsPanel.kt`: `CropToolSettingsPanel` (what it crops, Apply, Cancel, image-crop warning with Save first).
- `tools/Export/ExportToolSettingsPanel.kt`: `ExportToolSettingsPanel` (Export Settings: scope, slices, ratio, dimensions and units, output, grid).

- `etc_ink::Sheet` holds a wet wash, its brush and active cells. `Paper` supplies relief and fibre response. `Sample` carries motion, pressure and tip geometry. `rasterpaint::bristle::Wet` retains the sheet and its underlying image in the last decoded splotch for consecutive compatible strokes. Saved files retain baked pixels and wetting memory.
