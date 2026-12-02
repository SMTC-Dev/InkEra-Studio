package com.inkera.ui.controllers;

import com.inkera.util.AppLogger;

import javafx.application.Platform;
import javafx.geometry.Insets;
import javafx.geometry.Pos;
import javafx.scene.Scene;
import javafx.scene.control.Button;
import javafx.scene.control.ChoiceBox;
import javafx.scene.control.ComboBox;
import javafx.scene.control.Label;
import javafx.scene.control.RadioButton;
import javafx.scene.control.ScrollPane;
import javafx.scene.control.Slider;
import javafx.scene.control.TextField;
import javafx.scene.image.ImageView;
import javafx.scene.image.PixelBuffer;
import javafx.scene.image.PixelFormat;
import javafx.scene.image.WritableImage;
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

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.nio.ByteOrder;
import java.nio.IntBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.UUID;

public class ThreeDEditorWindow {

    private static final int RENDER_W = 1280;
    private static final int RENDER_H = 800;

    private final Stage stage = new Stage();
    private Arena arena;
    private MemorySegment pixelSegment;
    private PixelBuffer<IntBuffer> pixelBuffer;
    private MemorySegment engineHandle;

    private MethodHandle createEngineMH;
    private MethodHandle destroyEngineMH;
    private MethodHandle clearCanvasMH;
    private MethodHandle loadGuideMeshMH;
    private MethodHandle renderScenePreviewMH;

    private boolean previewDirty = false;
    private javafx.animation.AnimationTimer previewTimer;

    private String loadedModelPath = "";
    private float rotX = 0.35f;
    private float rotY = 0.65f;
    private float rotZ = 0.0f;
    private float scale = 220.0f;
    private float fovDistance = 5.0f;
    private float creaseAngle = 35.0f;

    // Zemin Grid ayarları
    private boolean showGrid = true;
    private float gridSpacing = 0.5f;
    private float gridHalfExtent = 3.0f;

    // Arka çizgiler ve ışık yüzeyi ayarları (sadece Gradyan aktif)
    private boolean showBackLines = true;
    private boolean showLightSurface = false;
    private final int lightMode = 0; // 0 = Gradyan
    private float lightDensity = 0.5f;

    // Kağıt oranı çerçevesi ("Serbest", "A4 Dikey", "A4 Yatay", "16:9")
    private String aspectRatioMode = "Serbest";

    // Fare ile kamera sürükleme durumu
    private double lastDragX = -1;
    private double lastDragY = -1;
    private boolean syncingSliders = false;

    private Slider rxSlider;
    private Slider rySlider;
    private Slider rzSlider;
    private Slider scaleSlider;
    private Slider fovSlider;
    private Rectangle aspectOverlayRect;

    private final Runnable onSavedCallback;

    public ThreeDEditorWindow(String initialSceneName, String initialModelPath, Runnable onSavedCallback) {
        this.onSavedCallback = onSavedCallback;
        this.loadedModelPath = initialModelPath != null ? initialModelPath : "";

        stage.setTitle("InkEra 3D Sahne Masası - " + initialSceneName);

        initNative();
        initPixelBuffer();

        BorderPane root = buildUI(initialSceneName);
        Scene scene = new Scene(root, 1280, 760);
        stage.setScene(scene);

        stage.setOnHidden(e -> dispose());
        startPreviewTimer();

        if (!loadedModelPath.isEmpty()) {
            loadMeshAndPreview(new File(loadedModelPath));
        } else {
            redrawPreview();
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
                        ValueLayout.ADDRESS,
                        ValueLayout.ADDRESS,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.JAVA_BOOLEAN,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_INT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_FLOAT,
                        ValueLayout.JAVA_INT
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

        StackPane viewportPane = new StackPane(renderView, aspectOverlayRect);
        viewportPane.setStyle("-fx-background-color: #181819;");
        renderView.fitWidthProperty().bind(viewportPane.widthProperty());
        renderView.fitHeightProperty().bind(viewportPane.heightProperty());

        viewportPane.widthProperty().addListener((o, ov, nv) -> updateAspectOverlay(viewportPane.getWidth(), viewportPane.getHeight()));
        viewportPane.heightProperty().addListener((o, ov, nv) -> updateAspectOverlay(viewportPane.getWidth(), viewportPane.getHeight()));

        viewportPane.setOnMousePressed(e -> {
            lastDragX = e.getX();
            lastDragY = e.getY();
        });
        viewportPane.setOnMouseDragged(e -> {
            if (lastDragX < 0 || lastDragY < 0) return;
            double dx = e.getX() - lastDragX;
            double dy = e.getY() - lastDragY;
            lastDragX = e.getX();
            lastDragY = e.getY();

            rotY = clampAngle((float) (rotY + dx * 0.01));
            rotX = clampAngle((float) (rotX + dy * 0.01));
            syncSlidersFromState();
            redrawPreview();
        });
        viewportPane.setOnScroll(e -> {
            if (e.getDeltaY() == 0) return;
            double factor = e.getDeltaY() > 0 ? 1.1 : 0.9;
            scale = Math.max(30.0f, Math.min(800.0f, (float) (scale * factor)));
            syncSlidersFromState();
            redrawPreview();
        });

        pane.setCenter(viewportPane);

        VBox sideContent = new VBox(12);
        sideContent.setPadding(new Insets(16));
        sideContent.setStyle("-fx-background-color: #252526;");

        Label headerLbl = new Label("3D Sahne & Kamera");
        headerLbl.setStyle("-fx-text-fill: #fdb547; -fx-font-size: 16px; -fx-font-weight: bold;");

        TextField sceneNameField = new TextField(initialSceneName);
        sceneNameField.setStyle("-fx-background-color: #1a1a1a; -fx-text-fill: white; -fx-border-color: #444; -fx-padding: 6;");

        Label fileStatusLbl = new Label(loadedModelPath.isEmpty() ? "Model seçilmedi (GLB / STL)" : Paths.get(loadedModelPath).getFileName().toString());
        fileStatusLbl.setStyle("-fx-text-fill: #bbb; -fx-font-size: 11px;");
        fileStatusLbl.setWrapText(true);

        Button openModelBtn = new Button("📂 GLB / STL Model Yükle");
        openModelBtn.setMaxWidth(Double.MAX_VALUE);
        openModelBtn.setStyle("-fx-background-color: #3c3f41; -fx-text-fill: white; -fx-padding: 8; -fx-cursor: hand;");
        openModelBtn.setOnAction(e -> {
            FileChooser chooser = new FileChooser();
            chooser.setTitle("3D Model Seç (.glb / .stl)");
            chooser.getExtensionFilters().addAll(
                new FileChooser.ExtensionFilter("3D Models (*.glb, *.stl)", "*.glb", "*.stl"),
                new FileChooser.ExtensionFilter("GLB Binary (*.glb)", "*.glb"),
                new FileChooser.ExtensionFilter("STL Mesh (*.stl)", "*.stl")
            );
            File chosen = chooser.showOpenDialog(stage);
            if (chosen != null && loadMeshAndPreview(chosen)) {
                fileStatusLbl.setText(chosen.getName());
            }
        });

        ComboBox<String> aspectCombo = new ComboBox<>();
        aspectCombo.getItems().addAll("Serbest", "A4 Dikey", "A4 Yatay", "16:9");
        aspectCombo.setValue(aspectRatioMode);
        aspectCombo.setMaxWidth(Double.MAX_VALUE);
        aspectCombo.setOnAction(e -> {
            aspectRatioMode = aspectCombo.getValue();
            updateAspectOverlay(viewportPane.getWidth(), viewportPane.getHeight());
        });

        rxSlider = makeSlider(-3.14, 3.14, rotX);
        rySlider = makeSlider(-3.14, 3.14, rotY);
        rzSlider = makeSlider(-3.14, 3.14, rotZ);
        scaleSlider = makeSlider(30.0, 800.0, scale);
        fovSlider = makeSlider(0.0, 15.0, fovDistance);
        Slider creaseSlider = makeSlider(5.0, 120.0, creaseAngle);
        Slider gridSpacingSlider = makeSlider(0.1, 2.0, gridSpacing);

        Runnable onCameraChanged = () -> {
            if (syncingSliders) return;
            rotX = (float) rxSlider.getValue();
            rotY = (float) rySlider.getValue();
            rotZ = (float) rzSlider.getValue();
            scale = (float) scaleSlider.getValue();
            fovDistance = (float) fovSlider.getValue();
            redrawPreview();
        };

        rxSlider.valueProperty().addListener((o, ov, nv) -> onCameraChanged.run());
        rySlider.valueProperty().addListener((o, ov, nv) -> onCameraChanged.run());
        rzSlider.valueProperty().addListener((o, ov, nv) -> onCameraChanged.run());
        scaleSlider.valueProperty().addListener((o, ov, nv) -> onCameraChanged.run());
        fovSlider.valueProperty().addListener((o, ov, nv) -> onCameraChanged.run());

        creaseSlider.valueProperty().addListener((o, ov, nv) -> {
            creaseAngle = nv.floatValue();
            if (!loadedModelPath.isEmpty()) {
                loadMeshAndPreview(new File(loadedModelPath));
            }
        });

        RadioButton gridToggle = new RadioButton("Grid (Açık / .i3d'ye Aktar)");
        gridToggle.setSelected(showGrid);
        gridToggle.setStyle("-fx-text-fill: #ddd; -fx-font-size: 11px;");

        gridSpacingSlider.setDisable(!showGrid);
        gridToggle.setOnAction(e -> {
            showGrid = gridToggle.isSelected();
            gridSpacingSlider.setDisable(!showGrid);
            redrawPreview();
        });

        gridSpacingSlider.valueProperty().addListener((o, ov, nv) -> {
            gridSpacing = Math.max(0.1f, nv.floatValue());
            redrawPreview();
        });

        RadioButton backLinesToggle = new RadioButton("Arka Çizgiler");
        backLinesToggle.setSelected(showBackLines);
        backLinesToggle.setStyle("-fx-text-fill: #ddd; -fx-font-size: 11px;");

        RadioButton lightSurfaceToggle = new RadioButton("Işık Yüzeyi");
        lightSurfaceToggle.setSelected(showLightSurface);
        lightSurfaceToggle.setStyle("-fx-text-fill: #ddd; -fx-font-size: 11px;");
        lightSurfaceToggle.setDisable(showBackLines);

        // Sadece Gradyan ışık modu aktif
        ChoiceBox<String> lightModeBox = new ChoiceBox<>();
        lightModeBox.getItems().add("Gradyan");
        lightModeBox.setValue("Gradyan");
        lightModeBox.setMaxWidth(Double.MAX_VALUE);
        lightModeBox.setDisable(true);

        Slider lightDensitySlider = makeSlider(0.1, 1.0, lightDensity);
        lightDensitySlider.setDisable(true);

        backLinesToggle.setOnAction(e -> {
            showBackLines = backLinesToggle.isSelected();
            if (showBackLines) {
                showLightSurface = false;
                lightSurfaceToggle.setSelected(false);
                lightSurfaceToggle.setDisable(true);
                lightModeBox.setDisable(true);
                lightDensitySlider.setDisable(true);
            } else {
                lightSurfaceToggle.setDisable(false);
            }
            redrawPreview();
        });

        lightSurfaceToggle.setOnAction(e -> {
            if (lightSurfaceToggle.isDisable()) return;
            showLightSurface = lightSurfaceToggle.isSelected();
            lightModeBox.setDisable(true);
            lightDensitySlider.setDisable(!showLightSurface);
            redrawPreview();
        });

        lightDensitySlider.valueProperty().addListener((o, ov, nv) -> {
            lightDensity = Math.max(0.1f, nv.floatValue());
            redrawPreview();
        });

        Region spacer = new Region();
        VBox.setVgrow(spacer, Priority.ALWAYS);

        Button saveBtn = new Button("💾 InkEra 3D (.i3d) Kaydet");
        saveBtn.setMaxWidth(Double.MAX_VALUE);
        saveBtn.setStyle("-fx-background-color: #fdb547; -fx-text-fill: #181819; -fx-font-weight: bold; -fx-padding: 10; -fx-cursor: hand;");
        saveBtn.setOnAction(e -> {
            String name = sceneNameField.getText().trim().isEmpty() ? "Adsız_3D_Sahne" : sceneNameField.getText().trim();
            saveInkEra3DScene(name);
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
            new Label("Sahne Adı:"), sceneNameField,
            openModelBtn,
            fileStatusLbl,
            new Label("Kağıt Oranı Çerçevesi:"), aspectCombo,
            labeledSlider("Kamera Açısı X", rxSlider),
            labeledSlider("Kamera Açısı Y", rySlider),
            labeledSlider("Kamera Açısı Z", rzSlider),
            labeledSlider("Kamera Yakınlık / Ölçek", scaleSlider),
            labeledSlider("Perspektif Mesafesi (0=Ortho)", fovSlider),
            labeledSlider("Keskin Kenar Açısı (°)", creaseSlider),
            labeledSlider("Zemin Grid Sıklığı", gridSpacingSlider),
            gridToggle,
            backLinesToggle,
            lightSurfaceToggle,
            new Label("Işık Modu:"), lightModeBox,
            labeledSlider("Işık Yoğunluğu", lightDensitySlider),
            spacer,
            saveBtn,
            footerBtns
        );

        ScrollPane rightScroll = new ScrollPane(sideContent);
        rightScroll.setPrefWidth(320);
        rightScroll.setFitToWidth(true);
        rightScroll.setHbarPolicy(ScrollPane.ScrollBarPolicy.NEVER);
        rightScroll.setStyle("-fx-background: #252526; -fx-background-color: #252526; -fx-border-color: #383838; -fx-border-width: 0 0 0 1;");

        pane.setRight(rightScroll);
        return pane;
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

    private void syncSlidersFromState() {
        syncingSliders = true;
        try {
            if (rxSlider != null) rxSlider.setValue(rotX);
            if (rySlider != null) rySlider.setValue(rotY);
            if (rzSlider != null) rzSlider.setValue(rotZ);
            if (scaleSlider != null) scaleSlider.setValue(scale);
            if (fovSlider != null) fovSlider.setValue(fovDistance);
        } finally {
            syncingSliders = false;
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

    private VBox labeledSlider(String title, Slider slider) {
        Label lbl = new Label(title);
        lbl.setStyle("-fx-text-fill: #ccc; -fx-font-size: 11px;");
        return new VBox(2, lbl, slider);
    }

    private boolean loadMeshAndPreview(File file) {
        if (loadGuideMeshMH == null || engineHandle == null) return false;
        try (Arena pathArena = Arena.ofConfined()) {
            MemorySegment pathSeg = pathArena.allocateFrom(file.getAbsolutePath());
            Object res = loadGuideMeshMH.invoke(engineHandle, pathSeg, creaseAngle);
            boolean ok = res instanceof Boolean b && b;
            if (ok) {
                this.loadedModelPath = file.getAbsolutePath();
                redrawPreview();
                return true;
            }
        } catch (Throwable t) {
            AppLogger.error("Model yüklenemedi: " + file.getAbsolutePath(), t);
        }
        return false;
    }

    private void startPreviewTimer() {
        previewTimer = new javafx.animation.AnimationTimer() {
            @Override
            public void handle(long now) {
                if (!previewDirty) return;
                previewDirty = false;
                flushPreviewNow();
            }
        };
        previewTimer.start();
    }

    private void redrawPreview() {
        previewDirty = true;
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
                    !loadedModelPath.isEmpty(),
                    showBackLines,
                    showLightSurface,
                    lightMode,
                    lightDensity,
                    0xFFF2F4F8,
                    rotX,
                    rotY,
                    rotZ,
                    scale,
                    fovDistance,
                    2
                );
            } else if (clearCanvasMH != null) {
                clearCanvasMH.invoke(engineHandle, pixelSegment, RENDER_W, RENDER_H, 0xFF181819);
            }
            if (pixelBuffer != null) {
                pixelBuffer.updateBuffer(b -> null);
            }
        } catch (Throwable t) {
            AppLogger.error("3D önizleme çizilemedi.", t);
        }
    }

    private void saveInkEra3DScene(String sceneName) {
        try {
            Path dir = Paths.get(System.getProperty("user.home"), ".config", "inkera", "3d");
            Files.createDirectories(dir);

            String safeName = sceneName.replaceAll("[/\\\\]", "_");
            Path i3dPath = dir.resolve(safeName + ".i3d");

            String modelName = loadedModelPath.isEmpty()
                ? "none"
                : Paths.get(loadedModelPath).getFileName().toString();

            String jsonMeta = "{\n"
                + "  \"id\": \"" + UUID.randomUUID() + "\",\n"
                + "  \"title\": \"" + escapeJson(sceneName) + "\",\n"
                + "  \"model\": \"" + escapeJson(modelName) + "\",\n"
                + "  \"modelPath\": \"" + escapeJson(loadedModelPath.replace("\\", "/")) + "\",\n"
                + "  \"camera\": {\n"
                + "    \"rotX\": " + rotX + ",\n"
                + "    \"rotY\": " + rotY + ",\n"
                + "    \"rotZ\": " + rotZ + ",\n"
                + "    \"scale\": " + scale + ",\n"
                + "    \"fovDistance\": " + fovDistance + ",\n"
                + "    \"aspectRatio\": \"" + escapeJson(aspectRatioMode) + "\"\n"
                + "  },\n"
                + "  \"guide\": {\n"
                + "    \"creaseAngle\": " + creaseAngle + ",\n"
                + "    \"showBackLines\": " + showBackLines + ",\n"
                + "    \"showLightSurface\": " + showLightSurface + ",\n"
                + "    \"lightMode\": \"gradient\",\n"
                + "    \"lightDensity\": " + lightDensity + ",\n"
                + "    \"exportGrid\": " + showGrid + ",\n"
                + "    \"gridSpacing\": " + (showGrid ? gridSpacing : 0.0f) + ",\n"
                + "    \"gridHalfExtent\": " + (showGrid ? gridHalfExtent : 0.0f) + "\n"
                + "  }\n"
                + "}\n";

            byte[] jsonBytes = jsonMeta.getBytes(StandardCharsets.UTF_8);

            ByteArrayOutputStream binBaos = new ByteArrayOutputStream();
            try (DataOutputStream dos = new DataOutputStream(binBaos)) {
                dos.writeFloat(rotX);
                dos.writeFloat(rotY);
                dos.writeFloat(rotZ);
                dos.writeFloat(scale);
                dos.writeFloat(fovDistance);
                dos.writeBoolean(showBackLines);
                dos.writeBoolean(showLightSurface);
                dos.writeInt(lightMode);
                dos.writeFloat(lightDensity);
                dos.writeBoolean(showGrid);
                dos.writeFloat(showGrid ? gridSpacing : 0.0f);
                dos.writeFloat(showGrid ? gridHalfExtent : 0.0f);
            }
            byte[] binBytes = binBaos.toByteArray();

            try (FileOutputStream fos = new FileOutputStream(i3dPath.toFile());
                 DataOutputStream out = new DataOutputStream(fos)) {
                out.writeBytes("I3D1");
                out.writeInt(1);
                out.writeInt(jsonBytes.length);
                out.write(jsonBytes);
                out.writeInt(binBytes.length);
                out.write(binBytes);
            }

            AppLogger.info("InkEra 3D sahnesi kaydedildi: " + i3dPath.toAbsolutePath());
        } catch (IOException e) {
            AppLogger.error("InkEra 3D sahnesi kaydedilemedi.", e);
        }
    }

    private static String escapeJson(String s) {
        return s == null ? "" : s.replace("\\", "\\\\").replace("\"", "\\\"");
    }

    private void dispose() {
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
