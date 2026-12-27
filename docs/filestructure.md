# Filestructure document

## File structure rules

All engine code lives in engine/

All UI code lives in interface/. Its Kotlin package is `com.extemporecreare.app.ui` (`interface` is a reserved word in Kotlin); dial tool settings windows are in interface/tools/<ToolName>/.

All tool code lives in tools/

All dependencies live in dependencies/

The Android app module lives in app/. Its Gradle build compiles the Kotlin in interface/, components/ and tools/, packages tools/Libraries/presets and tools/Libraries/textures (the Texture library's images) as assets, and packages the engine bridge library built from engine/.

## Existing file structure

The following is the existing file structure as a tree:

```
EXTEMPORECREARE
|-- .gitignore
|-- LICENSE
|-- README.md
|-- build.gradle.kts
|-- gradle.properties
|-- gradlew
|-- gradlew.bat
|-- settings.gradle.kts
|-- gradle/
|   |-- wrapper/
|       |-- gradle-wrapper.jar
|       |-- gradle-wrapper.properties
|-- app/
|   |-- build.gradle.kts
|   |-- src/
|       |-- main/
|           |-- AndroidManifest.xml
|-- components/
|   |-- readme.md
|   |-- boards/
|   |   |-- BoardGeometry.kt
|   |   |-- ReferenceBoard.kt
|   |-- color/
|   |   |-- ColorLibrary.kt
|   |   |-- ColorMath.kt
|   |-- debug/
|   |   |-- DebugMode.kt
|   |   |-- PenReading.kt
|   |-- documents/
|   |   |-- ColourSpace.kt
|   |   |-- CustomPaper.kt
|   |   |-- DocumentSettings.kt
|   |   |-- PaperStocks.kt
|   |   |-- RecentFiles.kt
|   |-- engine/
|   |   |-- EngineBoards.kt
|   |   |-- EngineBridge.kt
|   |   |-- InkCompute.kt
|   |   |-- EngineFiles.kt
|   |   |-- EnginePresets.kt
|   |   |-- UriReplace.kt
|   |-- settings/
|   |   |-- AppSettings.kt
|   |   |-- PressureCurve.kt
|   |-- storage/
|   |   |-- ChosenFolders.kt
|   |   |-- DeviceMemory.kt
|   |   |-- TempFiles.kt
|   |-- textures/
|   |   |-- TextureLibrary.kt
|   |-- tools/
|       |-- CanvasTool.kt
|       |-- DragBox.kt
|       |-- EngineAnswer.kt
|       |-- EngineTool.kt
|       |-- LivePath.kt
|       |-- RasterStrokeTool.kt
|       |-- StrokeFinish.kt
|       |-- StrokeGesture.kt
|       |-- StrokeMode.kt
|       |-- TipBrush.kt
|       |-- ToolPointer.kt
|       |-- ToolResult.kt
|       |-- ToolSettings.kt
|       |-- ToolSettingsStore.kt
|       |-- ToolUndoGroup.kt
|-- dependencies/
|   |-- readme.md
|   |-- craft-libs/
|       |-- LICENSE-APACHE
|       |-- LICENSE-MIT
|       |-- NOTICE
|       |-- README.md
|       |-- craft-affinity/ … linesweeper/ (28 crates, listed in its README.md)
|-- docs/
|   |-- Ex-Tempore-Creare_UI_Mockup_v10.html
|   |-- classes.md
|   |-- featurelist.md
|   |-- inkmodel.md
|   |-- filestructure.md
|   |-- planned.md
|   |-- resume.md
|   |-- variables.md
|   |-- optimization/
|   |   |-- README.md
|   |   |-- adaptive-timesteps.md
|   |   |-- analytical-evaporation.md
|   |   |-- analytical-fixation.md
|   |   |-- boundary-flux.md
|   |   |-- cell-classification.md
|   |   |-- event-scheduling.md
|   |   |-- fourier-diffusion.md
|   |   |-- gpu-compute.md
|   |   |-- implicit-integration.md
|   |   |-- multigrid.md
|   |   |-- optical-development.md
|   |   |-- paper-coefficients.md
|   |   |-- profiling-and-validation.md
|   |   |-- simd.md
|   |   |-- transport-model.md
|   |   |-- zero-transfer.md
|   |-- research/
|   |   |-- adf_study_notes.md
|   |-- Standardsdocs/
|   |   |-- applicationstandard.md
|   |   |-- filestandard.md
|   |   |-- Toolstandards/
|   |   |   |-- graphic_design_tools_and_filters.md
|   |   |   |-- toolstandard.md
|   |   |-- UIStandards/
|   |       |-- uistandards.md
|   |-- for_agents/
|       |-- bugcheck.md
|       |-- for_agents.md
|       |-- script_structure.md
|-- engine/
|   |-- paper/ (paper.py and generators/bake.py, generate.py, grain.py, gold.py, coldpress.py, xuan.py, presets.json)
|   |-- ASSETS.md
|   |-- ATTRIBUTION.md
|   |-- Cargo.lock
|   |-- Cargo.toml
|   |-- LICENSE-APACHE
|   |-- LICENSE-MIT
|   |-- NOTICE
|   |-- readme.md
|   |-- licenses/
|   |-- xtask/
|   |-- crates/
|       |-- affinity/
|       |-- ai/
|       |-- apischema/
|       |-- bridge/
|       |-- brush/
|       |-- color/
|       |-- doc/
|       |-- effects/
|       |-- engine/
|       |-- etcfile/
|       |-- geom/
|       |-- ink-sim/
|       |-- pathops/
|       |-- pdf/
|       |-- penreplay/
|       |-- render/
|       |-- svg/
|       |-- testkit/
|       |-- text/
|       |-- three-d/
|       |-- tools/
|       |-- trace/
|-- fonts/
|   |-- OFL-Inter.txt
|   |-- OFL-JetBrainsMono.txt
|   |-- OFL-SourceSans3.txt
|   |-- OFL-SourceSerif4.txt
|-- interface/
|   |-- MainActivity.kt
|   |-- readme.md
|   |-- board/
|   |   |-- BoardCanvas.kt
|   |-- canvas/
|   |   |-- Camera.kt
|   |   |-- EditorCanvasView.kt
|   |   |-- OverlayPainter.kt
|   |-- color/
|   |   |-- ColorWorkspace.kt
|   |   |-- MixingPad.kt
|   |-- common/
|   |   |-- ConfirmDialog.kt
|   |   |-- FieldFocus.kt
|   |   |-- MenuOption.kt
|   |-- debug/
|   |   |-- DebugOverlay.kt
|   |-- dial/
|   |   |-- ColorControl.kt
|   |   |-- DialGrip.kt
|   |   |-- DialSizeSlider.kt
|   |   |-- DialToolbar.kt
|   |   |-- DialTools.kt
|   |   |-- RotaryDial.kt
|   |   |-- ToolReadout.kt
|   |-- document/
|   |   |-- DocumentPresets.kt
|   |   |-- DocumentFields.kt
|   |   |-- NewDocumentDialog.kt
|   |   |-- PaperPicker.kt
|   |-- editor/
|   |   |-- EditorScreen.kt
|   |   |-- EditorState.kt
|   |   |-- MovablePanel.kt
|   |   |-- PanelLayout.kt
|   |   |-- ToolSettingsHost.kt
|   |-- panels/
|   |   |-- FloatingPanel.kt
|   |   |-- LayerCard.kt
|   |   |-- LayersPanel.kt
|   |   |-- MaskRow.kt
|   |   |-- ReferenceBoardPanel.kt
|   |   |-- TextureLibraryPanel.kt
|   |-- theme/
|   |   |-- EtcColors.kt
|   |-- settings/
|   |   |-- LicencesPage.kt
|   |   |-- PressureCurveSetting.kt
|   |   |-- SettingsControls.kt
|   |   |-- SettingsScreen.kt
|   |-- splash/
|   |   |-- SplashScreen.kt
|   |-- topbar/
|   |   |-- MainMenu.kt
|   |   |-- TopBar.kt
|   |-- tools/
|       |-- ToolSettingsControls.kt
|       |-- Brush/
|       |   |-- BrushToolSettingsPanel.kt
|       |-- Crop/
|       |   |-- CropToolSettingsPanel.kt
|       |-- Export/
|       |   |-- ExportToolSettingsPanel.kt
|       |-- Fill/
|       |   |-- FillToolSettingsPanel.kt
|       |-- InkBrush/
|       |   |-- InkBrushToolSettingsPanel.kt
|       |-- Marker/
|       |   |-- MarkerToolSettingsPanel.kt
|       |-- Pen/
|       |   |-- PenToolSettingsPanel.kt
|       |-- Pencil/
|       |   |-- PencilToolSettingsPanel.kt
|       |-- Shapes/
|           |-- ShapesToolSettingsPanel.kt
|-- tools/
    |-- readme.md
    |-- Brush/
    |   |-- BrushTool.kt
    |   |-- BrushToolSettings.kt
    |-- Crop/
    |   |-- CropMode.kt
    |   |-- CropTool.kt
    |-- Eraser/
    |   |-- EraserTool.kt
    |   |-- EraserToolSettings.kt
    |-- Export/
    |   |-- ExportScope.kt
    |   |-- ExportSlice.kt
    |   |-- ExportSliceCommands.kt
    |   |-- ExportSliceWriter.kt
    |   |-- ExportTool.kt
    |   |-- ExportUnits.kt
    |-- Fill/
    |   |-- FillTool.kt
    |   |-- FillToolSettings.kt
    |-- InkBrush/
    |   |-- InkBrushPresets.kt
    |   |-- InkBrushTool.kt
    |   |-- InkBrushToolSettings.kt
    |-- Marker/
    |   |-- MarkerTool.kt
    |   |-- MarkerToolSettings.kt
    |-- Move/
    |   |-- MoveTool.kt
    |-- Pen/
    |   |-- PenTool.kt
    |   |-- PenToolSettings.kt
    |-- Pencil/
    |   |-- PencilTool.kt
    |   |-- PencilToolSettings.kt
    |-- Selection/
    |   |-- SelectionTool.kt
    |-- Shapes/
    |   |-- ShapesTool.kt
    |   |-- ShapesToolSettings.kt
    |-- Libraries/
        |-- presets/
            |-- brushes/
            |-- gradients/
            |-- graphic-styles/
            |-- ink-brushes/
            |   |-- index.json
            |   |-- wet.json
            |   |-- dry.json
            |   |-- standard.json
            |-- patterns/
            |-- swatches/
            |-- symbols/
        |-- textures/
            |-- README.md
```

- `engine/crates/ink-sim/` holds the wet bristle solver (its only dependency is `rayon`, for ticks on several threads) and its transport tests. `engine/crates/engine/src/cmd/rasterpaint/bristle.rs` connects live strokes and stock sampling to that crate. InkLab uses the same crate by relative path.
