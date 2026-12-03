package com.inkera.ui.controllers;

import com.inkera.util.AppLogger;

import javafx.animation.AnimationTimer;
import javafx.animation.PauseTransition;
import javafx.application.Platform;
import javafx.geometry.Insets;
import javafx.geometry.Pos;
import javafx.scene.Scene;
import javafx.scene.control.Button;
import javafx.scene.control.ChoiceBox;
import javafx.scene.control.ColorPicker;
import javafx.scene.control.ComboBox;
import javafx.scene.control.Label;
import javafx.scene.control.ProgressBar;
import javafx.scene.control.RadioButton;
import javafx.scene.control.ScrollPane;
import javafx.scene.control.Slider;
import javafx.scene.control.TextField;
import javafx.scene.image.ImageView;
import javafx.scene.image.PixelBuffer;
import javafx.scene.image.PixelFormat;
import javafx.scene.image.WritableImage;
import javafx.scene.input.MouseButton;
import javafx.scene.layout.BorderPane;
import javafx.scene.layout.HBox;
import javafx.scene.layout.Priority;
import javafx.scene.layout.Region;
import javafx.scene.layout.StackPane;
import javafx.scene.layout.VBox;
import javafx.scene.paint.Color;
import javafx.scene.shape.Rectangle;
import javafx.stage.FileChooser;
import javafx.stage.Stage;
import javafx.util.Duration;

import java.io.File;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.nio.ByteOrder;
import java.nio.IntBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Locale;
import java.util.Objects;

public class ThreeDEditorWindow {

    private static final int RENDER_W = 1280;
    private static final int RENDER_H = 800;

    private final Stage stage = new Stage();
    private final Path targetFolder;
    private final Path initialI3dPath;
    private final Runnable onSavedCallback;

    private Arena arena;
    private MemorySegment pixelSegment;
    private PixelBuffer<IntBuffer> pixelBuffer;
    private MemorySegment engineHandle;

    private MethodHandle createEngineMH;
    private MethodHandle destroyEngineMH;
    private MethodHandle clearCanvasMH;
    private MethodHandle loadGuideMeshMH;
    private MethodHandle renderScenePreviewMH;
    private MethodHandle saveI3dSceneMH;
    private MethodHandle loadI3dSceneMH;

    private boolean previewDirty = false;
    private boolean fastProxyMode = false;
    private AnimationTimer previewTimer;
    private PauseTransition fullQualityDebounce;

    private boolean hasLoadedGeometry = false;
    private String loadedSourcePath = "";

    private float rotX = 0.35f;
    private float rotY = 0.65f;
    private float rotZ = 0.0f;
    private float scale = 220.0f;
    private float fovDistance = 5.0f;
    private float panX = 0.0f;
    private float panY = 0.0f;
    private float creaseAngle = 35.0f;
    private int strokeSize = 2;

    private int lineColorArgb = 0xFFF2F4F8;
    private int lightColorArgb = 0xFFF2F4F8;

    private boolean showGrid = true;
    private float gridSpacing = 0.5f;
    private float gridHalfExtent = 3.0f;

    private boolean showBackLines = true;
    private boolean showLightSurface = false;
    private final int lightMode = 0; // 0 = Gradyan
    private float lightDensity = 0.5f;

    private String aspectRatioMode = "Serbest";

    private double lastDragX = -1;
    private double lastDragY = -1;
    private boolean isPanning = false;
    private boolean syncingUI = false;

    private Slider rxSlider;
    private Slider rySlider;
    private Slider rzSlider;
    private Slider scaleSlider;
    private Slider fovSlider;
    private Slider creaseSlider;
    private Slider strokeSizeSlider;
    private Slider gridSpacingSlider;
    private Slider lightDensitySlider;
    private RadioButton gridToggle;
    private RadioButton backLinesToggle;
    private RadioButton lightSurfaceToggle;
    private ComboBox<String> aspectCombo;
    private Label fileStatusLbl;
    private Rectangle aspectOverlayRect;

    private HBox toastBox;
    private Label toastLabel;
    private ProgressBar toastProgress;

    public ThreeDEditorWindow(String initialSceneName, Path targetFolder, Path existingI3dPath, Runnable onSavedCallback) {
        this.targetFolder = targetFolder != null
            ? targetFolder
            : Paths.get(System.getProperty("user.home"), ".config", "inkera", "3d");
        this.initialI3dPath = existingI3dPath;
        this.onSavedCallback = onSavedCallback;

        stage.setTitle("InkEra 3D Sahne Masası - " + initialSceneName);

        initNative();
        initPixelBuffer();

        fullQualityDebounce = new PauseTransition(Duration.millis(180));
        fullQualityDebounce.setOnFinished(e -> requestFullQualityRender());

        BorderPane root = buildUI(initialSceneName);
        Scene scene = new Scene(root, 1280, 760);
        try {
            String css = Objects.requireNonNull(
                getClass().getResource("/com/inkera/styles/style.css")
            ).toExternalForm();
            scene.getStylesheets().add(css);
        } catch (Exception ignored) {
        }
        stage.setScene(scene);

        stage.setOnHidden(e -> dispose());
        startPreviewTimer();

        if (initialI3dPath != null && Files.exists(initialI3dPath)) {
            loadI3dFile(initialI3dPath.toFile());
        } else {
            redrawPreview(false);
        }
    }

    public void show() {
        stage.show();
        stage.toFront();
    }

    private void initNative() {
        try {
            String libPath = System.getProperty("user.dir") + "/src/main/rust/target/release/libinkera_engine.so";
            System.load(libPath);

            Linker linker = Linker.nativeLinker();
            SymbolLookup lookup = SymbolLookup.loaderLookup();

            createEngineMH = linker.downcallHandle(
                lookup.find("createEngine").orElseThrow(),
                FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT)
            );
            destroyEngineMH = linker.downcallHandle(
                lookup.find("destroyEngine").orElseThrow(),
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS)
            );
            clearCanvasMH = linker.downcallHandle(
                lookup.find("clearCanvas").orElseThrow(),
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT, ValueLayout.JAVA_INT)
            );
            loadGuideMeshMH = linker.downcallHandle(
                lookup.find("loadGuideMesh").orElseThrow(),
                FunctionDescriptor.of(ValueLayout.JAVA_BOOLEAN, ValueLayout.ADDRESS, ValueLayout.ADDRESS, ValueLayout.JAVA_FLOAT)
            );
            renderScenePreviewMH = lookup.find("renderScenePreview")
                .map(sym -> linker.downcallHandle(
                    sym,
                    FunctionDescriptor.of(
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.ADDRESS,      // 1. engineHandle
                        ValueLayout.ADDRESS,      // 2. pixelBuffer
                        ValueLayout.JAVA_INT,     // 3. width
                        ValueLayout.JAVA_INT,     // 4. height
                        ValueLayout.JAVA_INT,     // 5. bgArgb
                        ValueLayout.JAVA_BOOLEAN, // 6. showGrid
                        ValueLayout.JAVA_FLOAT,   // 7. gridHalfExtent
                        ValueLayout.JAVA_FLOAT,   // 8. gridSpacing
                        ValueLayout.JAVA_INT,     // 9. gridColorArgb
                        ValueLayout.JAVA_BOOLEAN, // 10. showMesh
                        ValueLayout.JAVA_BOOLEAN, // 11. showBackLines
                        ValueLayout.JAVA_BOOLEAN, // 12. showLightSurface
                        ValueLayout.JAVA_INT,     // 13. lightMode
                        ValueLayout.JAVA_FLOAT,   // 14. lightDensity
                        ValueLayout.JAVA_INT,     // 15. meshColorArgb (line)
                        ValueLayout.JAVA_INT,     // 16. lightColorArgb (material)
                        ValueLayout.JAVA_FLOAT,   // 17. rotX
                        ValueLayout.JAVA_FLOAT,   // 18. rotY
                        ValueLayout.JAVA_FLOAT,   // 19. rotZ
                        ValueLayout.JAVA_FLOAT,   // 20. scale
                        ValueLayout.JAVA_FLOAT,   // 21. fovDistance
                        ValueLayout.JAVA_FLOAT,   // 22. panX
                        ValueLayout.JAVA_FLOAT,   // 23. panY
                        ValueLayout.JAVA_INT,     // 24. strokeSize
                        ValueLayout.JAVA_BOOLEAN  // 25. fastProxy
                    )
                ))
                .orElse(null);

            saveI3dSceneMH = lookup.find("saveI3dScene")
                .map(sym -> linker.downcallHandle(
                    sym,
                    FunctionDescriptor.of(
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.ADDRESS,
                        ValueLayout.ADDRESS,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_INT
                    )
                ))
                .orElse(null);

            loadI3dSceneMH = lookup.find("loadI3dScene")
                .map(sym -> linker.downcallHandle(
                    sym,
                    FunctionDescriptor.of(
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.ADDRESS,
                        ValueLayout.ADDRESS,
                        ValueLayout.ADDRESS
                    )
                ))
                .orElse(null);

            engineHandle = (MemorySegment) createEngineMH.invoke(RENDER_W, RENDER_H);
        } catch (Throwable t) {
            AppLogger.error("3D Editor native motor başlatılamadı.", t);
        }
    }

    private void initPixelBuffer() {
        arena = Arena.ofShared();
        pixelSegment = arena.allocate((long) RENDER_W * RENDER_H * 4L, 4);
        IntBuffer buf = pixelSegment.asByteBuffer().order(ByteOrder.nativeOrder()).asIntBuffer();
        pixelBuffer = new PixelBuffer<>(RENDER_W, RENDER_H, buf, PixelFormat.getIntArgbPreInstance());
    }

    private BorderPane buildUI(String initialSceneName) {
        BorderPane pane = new BorderPane();
        pane.setStyle("-fx-background-color: #181819;");

        ImageView renderView = new ImageView(new WritableImage(pixelBuffer));
        renderView.setPreserveRatio(false);

        aspectOverlayRect = new Rectangle();
        aspectOverlayRect.setFill(Color.TRANSPARENT);
        aspectOverlayRect.setStroke(Color.web("#fdb547", 0.75));
        aspectOverlayRect.getStrokeDashArray().addAll(8.0, 6.0);
        aspectOverlayRect.setVisible(false);
        aspectOverlayRect.setMouseTransparent(true);

        toastLabel = new Label("İşleniyor...");
        toastLabel.getStyleClass().add("inkera-toast-label");
        toastProgress = new ProgressBar(ProgressBar.INDETERMINATE_PROGRESS);
        toastProgress.getStyleClass().add("inkera-toast-progress");

        toastBox = new HBox(12, toastLabel, toastProgress);
        toastBox.setAlignment(Pos.CENTER);
        toastBox.getStyleClass().add("inkera-toast");
        toastBox.setMaxSize(Region.USE_PREF_SIZE, Region.USE_PREF_SIZE);
        toastBox.setVisible(false);
        toastBox.setMouseTransparent(true);

        StackPane viewportPane = new StackPane(renderView, aspectOverlayRect, toastBox);
        StackPane.setAlignment(toastBox, Pos.BOTTOM_CENTER);
        StackPane.setMargin(toastBox, new Insets(0, 0, 22, 0));
        viewportPane.setStyle("-fx-background-color: #181819;");

        renderView.fitWidthProperty().bind(viewportPane.widthProperty());
        renderView.fitHeightProperty().bind(viewportPane.heightProperty());

        viewportPane.widthProperty().addListener((o, ov, nv) -> updateAspectOverlay(viewportPane.getWidth(), viewportPane.getHeight()));
        viewportPane.heightProperty().addListener((o, ov, nv) -> updateAspectOverlay(viewportPane.getWidth(), viewportPane.getHeight()));

        // Sol tık: döndürme | Orta tık: kamera taşıma (çift orta tık: merkeze sıfırla)
        viewportPane.setOnMousePressed(e -> {
            lastDragX = e.getX();
            lastDragY = e.getY();
            isPanning = (e.getButton() == MouseButton.MIDDLE);
            if (isPanning && e.getClickCount() == 2) {
                panX = 0.0f;
                panY = 0.0f;
                requestFullQualityRender();
            }
        });
        viewportPane.setOnMouseDragged(e -> {
            if (lastDragX < 0 || lastDragY < 0) return;
            double dx = e.getX() - lastDragX;
            double dy = e.getY() - lastDragY;
            lastDragX = e.getX();
            lastDragY = e.getY();

            if (isPanning || e.isMiddleButtonDown()) {
                double scaleX = RENDER_W / Math.max(1.0, viewportPane.getWidth());
                double scaleY = RENDER_H / Math.max(1.0, viewportPane.getHeight());
                panX += (float) (dx * scaleX);
                panY += (float) (dy * scaleY);
            } else {
                rotY = clampAngle((float) (rotY + dx * 0.01));
                rotX = clampAngle((float) (rotX + dy * 0.01));
                syncUIFromState();
            }
            fullQualityDebounce.stop();
            redrawPreview(true);
        });
        viewportPane.setOnMouseReleased(e -> {
            lastDragX = -1;
            lastDragY = -1;
            isPanning = false;
            if (fastProxyMode) {
                requestFullQualityRender();
            }
        });
        viewportPane.setOnScroll(e -> {
            if (e.getDeltaY() == 0) return;
            double factor = e.getDeltaY() > 0 ? 1.1 : 0.9;
            scale = Math.max(30.0f, Math.min(800.0f, (float) (scale * factor)));
            syncUIFromState();
            redrawPreview(true);
            fullQualityDebounce.playFromStart();
        });

        pane.setCenter(viewportPane);

        VBox sideContent = new VBox(10);
        sideContent.setPadding(new Insets(16));
        sideContent.setStyle("-fx-background-color: #252526;");

        Label headerLbl = new Label("3D Sahne & Kamera");
        headerLbl.setStyle("-fx-text-fill: #fdb547; -fx-font-size: 16px; -fx-font-weight: bold;");

        TextField sceneNameField = new TextField(initialSceneName);
        sceneNameField.setStyle("-fx-background-color: #1a1a1a; -fx-text-fill: white; -fx-border-color: #444; -fx-padding: 6;");

        fileStatusLbl = new Label(initialI3dPath != null ? initialI3dPath.getFileName().toString() : "Model seçilmedi (STL / GLB / INK3D)");
        fileStatusLbl.setStyle("-fx-text-fill: #bbb; -fx-font-size: 11px;");
        fileStatusLbl.setWrapText(true);

        Button openModelBtn = new Button("STL / OBJ / GLB / INK3D Yükle");
        openModelBtn.setMaxWidth(Double.MAX_VALUE);
        openModelBtn.setStyle("-fx-background-color: #3c3f41; -fx-text-fill: white; -fx-padding: 8; -fx-cursor: hand;");
        openModelBtn.setOnAction(e -> {
            FileChooser chooser = new FileChooser();
            chooser.setTitle("3D Model Seç (.stl / .glb / .obj / .ink3d)");
            chooser.getExtensionFilters().addAll(
                new FileChooser.ExtensionFilter("Desteklenen 3D (*.stl, *.glb, *.obj, *.ink3d)", "*.stl", "*.glb", "*.obj", "*.ink3d"),
                new FileChooser.ExtensionFilter("STL Mesh (*.stl)", "*.stl"),
                new FileChooser.ExtensionFilter("GLB Binary (*.glb)", "*.glb"),
                new FileChooser.ExtensionFilter("Wavefront OBJ (*.obj)", "*.obj"),
                new FileChooser.ExtensionFilter("InkEra 3D (*.ink3d)", "*.ink3d")
            );
            File chosen = chooser.showOpenDialog(stage);
            if (chosen != null) {
                if (chosen.getName().toLowerCase().endsWith(".ink3d")) {
                    loadI3dFile(chosen);
                } else {
                    loadStlMesh(chosen);
                }
            }
        });

        aspectCombo = new ComboBox<>();
        aspectCombo.getItems().addAll("Serbest", "A4 Dikey", "A4 Yatay", "16:9");
        aspectCombo.setValue(aspectRatioMode);
        aspectCombo.setMaxWidth(Double.MAX_VALUE);
        aspectCombo.setOnAction(e -> {
            if (syncingUI) return;
            aspectRatioMode = aspectCombo.getValue();
            updateAspectOverlay(viewportPane.getWidth(), viewportPane.getHeight());
        });

        rxSlider = makeSlider(-3.14, 3.14, rotX);
        rySlider = makeSlider(-3.14, 3.14, rotY);
        rzSlider = makeSlider(-3.14, 3.14, rotZ);
        scaleSlider = makeSlider(30.0, 800.0, scale);
        fovSlider = makeSlider(0.0, 15.0, fovDistance);
        creaseSlider = makeSlider(5.0, 120.0, creaseAngle);
        strokeSizeSlider = makeSlider(1.0, 10.0, strokeSize);
        gridSpacingSlider = makeSlider(0.1, 2.0, gridSpacing);

        Runnable onCameraSliderChanged = () -> {
            if (syncingUI) return;
            rotX = (float) rxSlider.getValue();
            rotY = (float) rySlider.getValue();
            rotZ = (float) rzSlider.getValue();
            scale = (float) scaleSlider.getValue();
            fovDistance = (float) fovSlider.getValue();
            redrawPreview(true);
            fullQualityDebounce.playFromStart();
        };

        rxSlider.valueProperty().addListener((o, ov, nv) -> onCameraSliderChanged.run());
        rySlider.valueProperty().addListener((o, ov, nv) -> onCameraSliderChanged.run());
        rzSlider.valueProperty().addListener((o, ov, nv) -> onCameraSliderChanged.run());
        scaleSlider.valueProperty().addListener((o, ov, nv) -> onCameraSliderChanged.run());
        fovSlider.valueProperty().addListener((o, ov, nv) -> onCameraSliderChanged.run());

        creaseSlider.valueChangingProperty().addListener((o, wasChanging, isChanging) -> {
            if (!isChanging && !syncingUI && !loadedSourcePath.isEmpty() && !loadedSourcePath.toLowerCase().endsWith(".ink3d")) {
                creaseAngle = (float) creaseSlider.getValue();
                loadStlMesh(new File(loadedSourcePath));
            }
        });

        strokeSizeSlider.valueProperty().addListener((o, ov, nv) -> {
            if (syncingUI) return;
            strokeSize = Math.max(1, Math.min(10, (int) Math.round(nv.doubleValue())));
            redrawPreview(true);
            fullQualityDebounce.playFromStart();
        });

        // Renk seçiciler (Çizgi ve Işık Materyali)
        ColorPicker lineColorPicker = new ColorPicker(Color.web("#F2F4F8"));
        lineColorPicker.setMaxWidth(Double.MAX_VALUE);
        lineColorPicker.setOnAction(e -> {
            lineColorArgb = colorToArgb(lineColorPicker.getValue());
            requestFullQualityRender();
        });

        ColorPicker lightColorPicker = new ColorPicker(Color.web("#F2F4F8"));
        lightColorPicker.setMaxWidth(Double.MAX_VALUE);
        lightColorPicker.setOnAction(e -> {
            lightColorArgb = colorToArgb(lightColorPicker.getValue());
            requestFullQualityRender();
        });

        HBox colorRow = new HBox(8,
            new VBox(2, makeSmallLabel("Çizgi Rengi"), lineColorPicker),
            new VBox(2, makeSmallLabel("Işık Materyali"), lightColorPicker)
        );
        HBox.setHgrow(colorRow.getChildren().get(0), Priority.ALWAYS);
        HBox.setHgrow(colorRow.getChildren().get(1), Priority.ALWAYS);

        gridToggle = new RadioButton("Grid (Açık / .ink3d'ye Aktar)");
        gridToggle.setSelected(showGrid);
        gridToggle.setStyle("-fx-text-fill: #ddd; -fx-font-size: 11px;");

        gridSpacingSlider.setDisable(!showGrid);
        gridToggle.setOnAction(e -> {
            showGrid = gridToggle.isSelected();
            gridSpacingSlider.setDisable(!showGrid);
            requestFullQualityRender();
        });

        gridSpacingSlider.valueProperty().addListener((o, ov, nv) -> {
            if (syncingUI) return;
            gridSpacing = Math.max(0.1f, nv.floatValue());
            redrawPreview(true);
            fullQualityDebounce.playFromStart();
        });

        backLinesToggle = new RadioButton("Arka Çizgiler");
        backLinesToggle.setSelected(showBackLines);
        backLinesToggle.setStyle("-fx-text-fill: #ddd; -fx-font-size: 11px;");

        lightSurfaceToggle = new RadioButton("Işık Yüzeyi");
        lightSurfaceToggle.setSelected(showLightSurface);
        lightSurfaceToggle.setStyle("-fx-text-fill: #ddd; -fx-font-size: 11px;");
        lightSurfaceToggle.setDisable(showBackLines);

        ChoiceBox<String> lightModeBox = new ChoiceBox<>();
        lightModeBox.getItems().add("Gradyan");
        lightModeBox.setValue("Gradyan");
        lightModeBox.setMaxWidth(Double.MAX_VALUE);
        lightModeBox.setDisable(true);

        lightDensitySlider = makeSlider(0.1, 1.0, lightDensity);
        lightDensitySlider.setDisable(true);

        backLinesToggle.setOnAction(e -> {
            showBackLines = backLinesToggle.isSelected();
            if (showBackLines) {
                showLightSurface = false;
                lightSurfaceToggle.setSelected(false);
                lightSurfaceToggle.setDisable(true);
                lightDensitySlider.setDisable(true);
            } else {
                lightSurfaceToggle.setDisable(false);
            }
            requestFullQualityRender();
        });

        lightSurfaceToggle.setOnAction(e -> {
            if (lightSurfaceToggle.isDisable()) return;
            showLightSurface = lightSurfaceToggle.isSelected();
            lightDensitySlider.setDisable(!showLightSurface);
            requestFullQualityRender();
        });

        lightDensitySlider.valueProperty().addListener((o, ov, nv) -> {
            if (syncingUI) return;
            lightDensity = Math.max(0.1f, nv.floatValue());
            redrawPreview(true);
            fullQualityDebounce.playFromStart();
        });

        Region spacer = new Region();
        VBox.setVgrow(spacer, Priority.ALWAYS);

        Button saveBtn = new Button("💾 InkEra 3D (.ink3d) Kaydet");
        saveBtn.setMaxWidth(Double.MAX_VALUE);
        saveBtn.setStyle("-fx-background-color: #fdb547; -fx-text-fill: #181819; -fx-font-weight: bold; -fx-padding: 10; -fx-cursor: hand;");
        saveBtn.setOnAction(e -> {
            String name = sceneNameField.getText().trim().isEmpty() ? "Adsız_3D_Sahne" : sceneNameField.getText().trim();
            saveBinaryI3dScene(name);
            if (onSavedCallback != null) onSavedCallback.run();
        });

        HBox footerBtns = new HBox(8);
        Button closeBtn = new Button("Kapat");
        closeBtn.setStyle("-fx-background-color: #3c3f41; -fx-text-fill: white; -fx-padding: 6 14;");
        closeBtn.setOnAction(e -> stage.close());
        footerBtns.setAlignment(Pos.CENTER_RIGHT);
        footerBtns.getChildren().add(closeBtn);

        sideContent.getChildren().addAll(
            headerLbl,
            makeSmallLabel("Sahne Adı:"), sceneNameField,
            openModelBtn,
            fileStatusLbl,
            makeSmallLabel("Kağıt Oranı Çerçevesi:"), aspectCombo,
            labeledSliderWithInput("Kamera Açısı X", rxSlider, false, null),
            labeledSliderWithInput("Kamera Açısı Y", rySlider, false, null),
            labeledSliderWithInput("Kamera Açısı Z", rzSlider, false, null),
            labeledSliderWithInput("Kamera Yakınlık / Ölçek", scaleSlider, true, null),
            labeledSliderWithInput("Perspektif Mesafesi (0=Ortho)", fovSlider, false, null),
            labeledSliderWithInput("Keskin Kenar Açısı (°)", creaseSlider, true, () -> {
                if (!loadedSourcePath.isEmpty() && !loadedSourcePath.toLowerCase().endsWith(".ink3d")) {
                    creaseAngle = (float) creaseSlider.getValue();
                    loadStlMesh(new File(loadedSourcePath));
                }
            }),
            labeledSliderWithInput("Çizgi Kalınlığı (px)", strokeSizeSlider, true, null),
            colorRow,
            labeledSliderWithInput("Zemin Grid Sıklığı", gridSpacingSlider, false, null),
            gridToggle,
            backLinesToggle,
            lightSurfaceToggle,
            makeSmallLabel("Işık Modu:"), lightModeBox,
            labeledSliderWithInput("Işık Yoğunluğu", lightDensitySlider, false, null),
            spacer,
            saveBtn,
            footerBtns
        );

        ScrollPane rightScroll = new ScrollPane(sideContent);
        rightScroll.setPrefWidth(330);
        rightScroll.setFitToWidth(true);
        rightScroll.setHbarPolicy(ScrollPane.ScrollBarPolicy.NEVER);
        rightScroll.setStyle("-fx-background: #252526; -fx-background-color: #252526; -fx-border-color: #383838; -fx-border-width: 0 0 0 1;");

        pane.setRight(rightScroll);
        return pane;
    }

    private static Label makeSmallLabel(String text) {
        Label lbl = new Label(text);
        lbl.setStyle("-fx-text-fill: #ccc; -fx-font-size: 11px;");
        return lbl;
    }

    private static int colorToArgb(Color c) {
        int a = (int) Math.round(c.getOpacity() * 255.0);
        int r = (int) Math.round(c.getRed() * 255.0);
        int g = (int) Math.round(c.getGreen() * 255.0);
        int b = (int) Math.round(c.getBlue() * 255.0);
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    private VBox labeledSliderWithInput(String title, Slider slider, boolean isInteger, Runnable onDirectCommit) {
        Label lbl = makeSmallLabel(title);
        TextField valField = new TextField(formatNumber(slider.getValue(), isInteger));
        valField.setPrefWidth(60);
        valField.setStyle("-fx-background-color: #1a1a1a; -fx-text-fill: #fdb547; -fx-border-color: #444; -fx-font-size: 11px; -fx-padding: 2 5;");

        slider.valueProperty().addListener((o, ov, nv) -> {
            if (!valField.isFocused()) {
                valField.setText(formatNumber(nv.doubleValue(), isInteger));
            }
        });

        Runnable commit = () -> {
            try {
                double parsed = Double.parseDouble(valField.getText().trim().replace(',', '.'));
                double clamped = Math.max(slider.getMin(), Math.min(slider.getMax(), parsed));
                if (isInteger) clamped = Math.round(clamped);
                slider.setValue(clamped);
                valField.setText(formatNumber(clamped, isInteger));
                if (onDirectCommit != null) onDirectCommit.run();
            } catch (NumberFormatException ignored) {
                valField.setText(formatNumber(slider.getValue(), isInteger));
            }
        };

        valField.setOnAction(e -> commit.run());
        valField.focusedProperty().addListener((o, wasFocused, isFocused) -> {
            if (!isFocused) commit.run();
        });

        Region gap = new Region();
        HBox.setHgrow(gap, Priority.ALWAYS);
        HBox topRow = new HBox(6, lbl, gap, valField);
        topRow.setAlignment(Pos.CENTER_LEFT);
        return new VBox(3, topRow, slider);
    }

    private static String formatNumber(double v, boolean isInteger) {
        return isInteger ? String.valueOf((int) Math.round(v)) : String.format(Locale.US, "%.2f", v);
    }

    private void showToast(String message) {
        if (toastBox == null) return;
        toastLabel.setText(message);
        toastBox.setVisible(true);
    }

    private void hideToast() {
        if (toastBox == null) return;
        toastBox.setVisible(false);
    }

    private void requestFullQualityRender() {
        if (!hasLoadedGeometry) {
            redrawPreview(false);
            return;
        }
        showToast("Tam detay işleniyor...");
        Platform.runLater(() -> redrawPreview(false));
    }

    private void loadStlMesh(File file) {
        if (loadGuideMeshMH == null || engineHandle == null) return;
        showToast("Model yükleniyor...");
        Platform.runLater(() -> {
            try (Arena pathArena = Arena.ofConfined()) {
                MemorySegment pathSeg = pathArena.allocateFrom(file.getAbsolutePath());
                Object res = loadGuideMeshMH.invoke(engineHandle, pathSeg, creaseAngle);
                boolean ok = res instanceof Boolean b && b;
                if (ok) {
                    this.hasLoadedGeometry = true;
                    this.loadedSourcePath = file.getAbsolutePath();
                    if (fileStatusLbl != null) fileStatusLbl.setText(file.getName());
                    redrawPreview(false);
                } else {
                    hideToast();
                }
            } catch (Throwable t) {
                hideToast();
                AppLogger.error("Model yüklenemedi: " + file.getAbsolutePath(), t);
            }
        });
    }

    private void loadI3dFile(File file) {
        if (loadI3dSceneMH == null || engineHandle == null) return;
        showToast(".ink3d sahnesi açılıyor...");
        Platform.runLater(() -> {
            try (Arena tmpArena = Arena.ofConfined()) {
                MemorySegment pathSeg = tmpArena.allocateFrom(file.getAbsolutePath());
                MemorySegment metaSeg = tmpArena.allocate(44, 4);
                Object res = loadI3dSceneMH.invoke(engineHandle, pathSeg, metaSeg);
                boolean ok = res instanceof Boolean b && b;
                if (ok) {
                    rotX = metaSeg.get(ValueLayout.JAVA_FLOAT, 0);
                    rotY = metaSeg.get(ValueLayout.JAVA_FLOAT, 4);
                    rotZ = metaSeg.get(ValueLayout.JAVA_FLOAT, 8);
                    scale = metaSeg.get(ValueLayout.JAVA_FLOAT, 12);
                    fovDistance = metaSeg.get(ValueLayout.JAVA_FLOAT, 16);
                    creaseAngle = metaSeg.get(ValueLayout.JAVA_FLOAT, 20);
                    gridSpacing = metaSeg.get(ValueLayout.JAVA_FLOAT, 24);
                    gridHalfExtent = metaSeg.get(ValueLayout.JAVA_FLOAT, 28);
                    lightDensity = metaSeg.get(ValueLayout.JAVA_FLOAT, 32);
                    int flags = metaSeg.get(ValueLayout.JAVA_INT, 36);
                    int aspectInt = metaSeg.get(ValueLayout.JAVA_INT, 40);

                    showGrid = (flags & 1) != 0;
                    showBackLines = (flags & 2) != 0;
                    showLightSurface = !showBackLines && ((flags & 4) != 0);
                    aspectRatioMode = switch (aspectInt) {
                        case 1 -> "A4 Dikey";
                        case 2 -> "A4 Yatay";
                        case 3 -> "16:9";
                        default -> "Serbest";
                    };

                    this.hasLoadedGeometry = true;
                    this.loadedSourcePath = file.getAbsolutePath();
                    if (fileStatusLbl != null) fileStatusLbl.setText(file.getName());
                    syncUIFromState();
                    redrawPreview(false);
                } else {
                    hideToast();
                }
            } catch (Throwable t) {
                hideToast();
                AppLogger.error(".ink3d sahnesi yüklenemedi: " + file.getAbsolutePath(), t);
            }
        });
    }

    private void saveBinaryI3dScene(String sceneName) {
        if (saveI3dSceneMH == null || engineHandle == null) return;
        showToast(".ink3d kaydediliyor...");
        Platform.runLater(() -> {
            if (engineHandle == null) return;
            try (Arena pathArena = Arena.ofConfined()) {
                Files.createDirectories(targetFolder);
                String safeName = sceneName.replaceAll("[/\\\\]", "_");
                Path i3dPath = targetFolder.resolve(safeName + ".ink3d");

                int flags = (showGrid ? 1 : 0)
                    | (showBackLines ? 2 : 0)
                    | (showLightSurface ? 4 : 0);
                int aspectInt = switch (aspectRatioMode) {
                    case "A4 Dikey" -> 1;
                    case "A4 Yatay" -> 2;
                    case "16:9" -> 3;
                    default -> 0;
                };

                MemorySegment pathSeg = pathArena.allocateFrom(i3dPath.toAbsolutePath().toString());
                Object res = saveI3dSceneMH.invoke(
                    engineHandle,
                    pathSeg,
                    rotX,
                    rotY,
                    rotZ,
                    scale,
                    fovDistance,
                    creaseAngle,
                    gridSpacing,
                    gridHalfExtent,
                    lightDensity,
                    flags,
                    aspectInt
                );
                boolean ok = res instanceof Boolean b && b;
                if (ok) {
                    AppLogger.info("Binary .ink3d sahnesi kaydedildi: " + i3dPath.toAbsolutePath());
                }
            } catch (Throwable t) {
                AppLogger.error("Binary .ink3d sahnesi kaydedilemedi.", t);
            } finally {
                hideToast();
            }
        });
    }

    private void updateAspectOverlay(double areaW, double areaH) {
        if (aspectOverlayRect == null || areaW <= 0 || areaH <= 0) return;
        Double ratio = switch (aspectRatioMode) {
            case "A4 Dikey" -> 2480.0 / 3508.0;
            case "A4 Yatay" -> 3508.0 / 2480.0;
            case "16:9" -> 16.0 / 9.0;
            default -> null;
        };
        if (ratio == null) {
            aspectOverlayRect.setVisible(false);
            return;
        }
        double padW = areaW * 0.85;
        double padH = areaH * 0.85;
        double rectW;
        double rectH;
        if (padW / padH > ratio) {
            rectH = padH;
            rectW = rectH * ratio;
        } else {
            rectW = padW;
            rectH = rectW / ratio;
        }
        aspectOverlayRect.setWidth(rectW);
        aspectOverlayRect.setHeight(rectH);
        aspectOverlayRect.setVisible(true);
    }

    private void syncUIFromState() {
        syncingUI = true;
        try {
            if (rxSlider != null) rxSlider.setValue(rotX);
            if (rySlider != null) rySlider.setValue(rotY);
            if (rzSlider != null) rzSlider.setValue(rotZ);
            if (scaleSlider != null) scaleSlider.setValue(scale);
            if (fovSlider != null) fovSlider.setValue(fovDistance);
            if (creaseSlider != null) creaseSlider.setValue(creaseAngle);
            if (strokeSizeSlider != null) strokeSizeSlider.setValue(strokeSize);
            if (gridSpacingSlider != null) {
                gridSpacingSlider.setValue(gridSpacing);
                gridSpacingSlider.setDisable(!showGrid);
            }
            if (gridToggle != null) gridToggle.setSelected(showGrid);
            if (backLinesToggle != null) backLinesToggle.setSelected(showBackLines);
            if (lightSurfaceToggle != null) {
                lightSurfaceToggle.setSelected(showLightSurface);
                lightSurfaceToggle.setDisable(showBackLines);
            }
            if (lightDensitySlider != null) {
                lightDensitySlider.setValue(lightDensity);
                lightDensitySlider.setDisable(!showLightSurface);
            }
            if (aspectCombo != null) aspectCombo.setValue(aspectRatioMode);
        } finally {
            syncingUI = false;
        }
    }

    private float clampAngle(float rad) {
        while (rad > Math.PI) rad -= (float) (2.0 * Math.PI);
        while (rad < -Math.PI) rad += (float) (2.0 * Math.PI);
        return rad;
    }

    private Slider makeSlider(double min, double max, double val) {
        Slider s = new Slider(min, max, val);
        s.setShowTickMarks(false);
        return s;
    }

    private void startPreviewTimer() {
        previewTimer = new AnimationTimer() {
            @Override
            public void handle(long now) {
                if (!previewDirty) return;
                previewDirty = false;
                flushPreviewNow();
            }
        };
        previewTimer.start();
    }

    private void redrawPreview(boolean fastProxy) {
        this.fastProxyMode = fastProxy;
        this.previewDirty = true;
    }

    private void flushPreviewNow() {
        if (engineHandle == null || pixelSegment == null || pixelBuffer == null) return;
        try {
            if (renderScenePreviewMH != null) {
                renderScenePreviewMH.invoke(
                    engineHandle,
                    pixelSegment,
                    RENDER_W,
                    RENDER_H,
                    0xFF181819,
                    showGrid,
                    gridHalfExtent,
                    gridSpacing,
                    0xFF6E737B,
                    hasLoadedGeometry,
                    showBackLines,
                    showLightSurface,
                    lightMode,
                    lightDensity,
                    lineColorArgb,
                    lightColorArgb,
                    rotX,
                    rotY,
                    rotZ,
                    scale,
                    fovDistance,
                    panX,
                    panY,
                    strokeSize,
                    fastProxyMode
                );
            } else if (clearCanvasMH != null) {
                clearCanvasMH.invoke(engineHandle, pixelSegment, RENDER_W, RENDER_H, 0xFF181819);
            }
            if (pixelBuffer != null) {
                pixelBuffer.updateBuffer(b -> null);
            }
        } catch (Throwable t) {
            AppLogger.error("3D önizleme çizilemedi.", t);
        } finally {
            if (!fastProxyMode) {
                hideToast();
            }
        }
    }

    private void dispose() {
        if (fullQualityDebounce != null) {
            fullQualityDebounce.stop();
        }
        if (previewTimer != null) {
            previewTimer.stop();
            previewTimer = null;
        }

        PixelBuffer<IntBuffer> bufRef = this.pixelBuffer;
        this.pixelBuffer = null;
        this.pixelSegment = null;

        try {
            if (destroyEngineMH != null && engineHandle != null) {
                destroyEngineMH.invoke(engineHandle);
                engineHandle = null;
            }
        } catch (Throwable ignored) {}

        if (bufRef != null && arena != null) {
            Arena arenaRef = this.arena;
            this.arena = null;
            Platform.runLater(() -> {
                try {
                    arenaRef.close();
                } catch (Throwable ignored) {}
            });
        } else if (arena != null) {
            try {
                arena.close();
            } catch (Throwable ignored) {}
            arena = null;
        }
    }
}
