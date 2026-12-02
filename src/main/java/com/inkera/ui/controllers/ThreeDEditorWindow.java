package com.inkera.ui.controllers;

import com.inkera.util.AppLogger;

import javafx.geometry.Insets;
import javafx.geometry.Pos;
import javafx.scene.Scene;
import javafx.scene.control.Button;
import javafx.scene.control.Label;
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
import javafx.stage.FileChooser;
import javafx.stage.Stage;

import java.io.File;
import java.io.FileWriter;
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
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.UUID;

public class ThreeDEditorWindow {

    private static final int PREVIEW_W = 800;
    private static final int PREVIEW_H = 600;

    private final Stage stage = new Stage();
    private Arena arena;
    private MemorySegment pixelSegment;
    private PixelBuffer<IntBuffer> pixelBuffer;
    private MemorySegment engineHandle;

    private MethodHandle createEngineMH;
    private MethodHandle destroyEngineMH;
    private MethodHandle clearCanvasMH;
    private MethodHandle loadGuideMeshMH;
    private MethodHandle renderGuideMeshMH;

    private String loadedModelPath = "";
    private float rotX = 0.35f;
    private float rotY = 0.65f;
    private float rotZ = 0.0f;
    private float scale = 180.0f;
    private float fovDistance = 5.0f;
    private float creaseAngle = 35.0f;

    private Runnable onSavedCallback;

    public ThreeDEditorWindow(String initialSceneName, String initialModelPath, Runnable onSavedCallback) {
        this.onSavedCallback = onSavedCallback;
        this.loadedModelPath = initialModelPath != null ? initialModelPath : "";

        stage.setTitle("InkEra 3D Sahne Masası - " + initialSceneName);

        initNative();
        initPixelBuffer();

        BorderPane root = buildUI(initialSceneName);
        Scene scene = new Scene(root, 1120, 680);
        stage.setScene(scene);

        stage.setOnHidden(e -> dispose());

        if (!loadedModelPath.isEmpty()) {
            loadMeshAndPreview(new File(loadedModelPath));
        } else {
            clearPreview();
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
            renderGuideMeshMH = linker.downcallHandle(
                lookup.find("renderGuideMesh").orElseThrow(),
                FunctionDescriptor.of(
                    ValueLayout.JAVA_BOOLEAN,
                    ValueLayout.ADDRESS,
                    ValueLayout.ADDRESS,
                    ValueLayout.JAVA_INT,
                    ValueLayout.JAVA_INT,
                    ValueLayout.JAVA_FLOAT,
                    ValueLayout.JAVA_FLOAT,
                    ValueLayout.JAVA_FLOAT,
                    ValueLayout.JAVA_FLOAT,
                    ValueLayout.JAVA_FLOAT,
                    ValueLayout.JAVA_INT,
                    ValueLayout.JAVA_INT
                )
            );

            engineHandle = (MemorySegment) createEngineMH.invokeExact(PREVIEW_W, PREVIEW_H);
        } catch (Throwable t) {
            AppLogger.error("3D Editor native motor başlatılamadı.", t);
        }
    }

    private void initPixelBuffer() {
        arena = Arena.ofShared();
        pixelSegment = arena.allocate((long) PREVIEW_W * PREVIEW_H * 4L, 4);
        IntBuffer buf = pixelSegment.asByteBuffer().order(ByteOrder.nativeOrder()).asIntBuffer();
        pixelBuffer = new PixelBuffer<>(PREVIEW_W, PREVIEW_H, buf, PixelFormat.getIntArgbPreInstance());
    }

    private BorderPane buildUI(String initialSceneName) {
        BorderPane pane = new BorderPane();
        pane.setStyle("-fx-background-color: #1e1e1e;");

        ImageView previewView = new ImageView(new WritableImage(pixelBuffer));
        previewView.setFitWidth(PREVIEW_W);
        previewView.setFitHeight(PREVIEW_H);
        previewView.setPreserveRatio(true);

        StackPane centerPane = new StackPane(previewView);
        centerPane.setStyle("-fx-background-color: #2b2b2b;");
        pane.setCenter(centerPane);

        VBox sidePanel = new VBox(12);
        sidePanel.setPrefWidth(300);
        sidePanel.setPadding(new Insets(16));
        sidePanel.setStyle("-fx-background-color: #252526; -fx-border-color: #383838; -fx-border-width: 0 0 0 1;");

        Label headerLbl = new Label("3D Rehber & Poz Ayarları");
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
            if (chosen != null) {
                if (loadMeshAndPreview(chosen)) {
                    fileStatusLbl.setText(chosen.getName());
                }
            }
        });

        Slider rxSlider = makeSlider(-3.14, 3.14, rotX);
        Slider rySlider = makeSlider(-3.14, 3.14, rotY);
        Slider rzSlider = makeSlider(-3.14, 3.14, rotZ);
        Slider scaleSlider = makeSlider(40.0, 500.0, scale);
        Slider fovSlider = makeSlider(0.0, 15.0, fovDistance);
        Slider creaseSlider = makeSlider(5.0, 120.0, creaseAngle);

        Runnable onTransformChanged = () -> {
            rotX = (float) rxSlider.getValue();
            rotY = (float) rySlider.getValue();
            rotZ = (float) rzSlider.getValue();
            scale = (float) scaleSlider.getValue();
            fovDistance = (float) fovSlider.getValue();
            redrawPreview();
        };

        rxSlider.valueProperty().addListener((o, ov, nv) -> onTransformChanged.run());
        rySlider.valueProperty().addListener((o, ov, nv) -> onTransformChanged.run());
        rzSlider.valueProperty().addListener((o, ov, nv) -> onTransformChanged.run());
        scaleSlider.valueProperty().addListener((o, ov, nv) -> onTransformChanged.run());
        fovSlider.valueProperty().addListener((o, ov, nv) -> onTransformChanged.run());

        creaseSlider.valueProperty().addListener((o, ov, nv) -> {
            creaseAngle = (float) nv.floatValue();
            if (!loadedModelPath.isEmpty()) {
                loadMeshAndPreview(new File(loadedModelPath));
            }
        });

        Region spacer = new Region();
        VBox.setVgrow(spacer, Priority.ALWAYS);

        Button saveBtn = new Button("💾 Sahneyi ~/.config/inkera/3d'ye Kaydet");
        saveBtn.setMaxWidth(Double.MAX_VALUE);
        saveBtn.setStyle("-fx-background-color: #fdb547; -fx-text-fill: #181819; -fx-font-weight: bold; -fx-padding: 10; -fx-cursor: hand;");
        saveBtn.setOnAction(e -> {
            String name = sceneNameField.getText().trim().isEmpty() ? "Adsız_3D_Sahne" : sceneNameField.getText().trim();
            saveSceneJson(name);
            if (onSavedCallback != null) onSavedCallback.run();
        });

        HBox footerBtns = new HBox(8);
        Button closeBtn = new Button("Kapat");
        closeBtn.setStyle("-fx-background-color: #3c3f41; -fx-text-fill: white; -fx-padding: 6 14;");
        closeBtn.setOnAction(e -> stage.close());
        footerBtns.setAlignment(Pos.CENTER_RIGHT);
        footerBtns.getChildren().add(closeBtn);

        sidePanel.getChildren().addAll(
            headerLbl,
            new Label("Sahne Adı:"), sceneNameField,
            openModelBtn,
            fileStatusLbl,
            labeledSlider("Rotasyon X (A)", rxSlider),
            labeledSlider("Rotasyon Y (B)", rySlider),
            labeledSlider("Rotasyon Z (C)", rzSlider),
            labeledSlider("Ölçek (Scale)", scaleSlider),
            labeledSlider("Perspektif (FOV Dist, 0=Ortho)", fovSlider),
            labeledSlider("Keskin Kenar Açısı (°)", creaseSlider),
            spacer,
            saveBtn,
            footerBtns
        );

        pane.setRight(sidePanel);
        return pane;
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
            boolean ok = (boolean) loadGuideMeshMH.invokeExact(engineHandle, pathSeg, creaseAngle);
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

    private void clearPreview() {
        if (clearCanvasMH == null || engineHandle == null || pixelSegment == null) return;
        try {
            clearCanvasMH.invokeExact(engineHandle, pixelSegment, PREVIEW_W, PREVIEW_H, 0xFFFFFFFF);
            pixelBuffer.updateBuffer(b -> null);
        } catch (Throwable t) {
            AppLogger.error("Önizleme temizlenemedi.", t);
        }
    }

    private void redrawPreview() {
        if (clearCanvasMH == null || renderGuideMeshMH == null || engineHandle == null || pixelSegment == null) return;
        try {
            clearCanvasMH.invokeExact(engineHandle, pixelSegment, PREVIEW_W, PREVIEW_H, 0xFFFFFFFF);
            renderGuideMeshMH.invokeExact(
                engineHandle,
                pixelSegment,
                PREVIEW_W,
                PREVIEW_H,
                rotX,
                rotY,
                rotZ,
                scale,
                fovDistance,
                0xFFFF8800,
                2
            );
            pixelBuffer.updateBuffer(b -> null);
        } catch (Throwable t) {
            AppLogger.error("3D önizleme çizilemedi.", t);
        }
    }

    private void saveSceneJson(String sceneName) {
        try {
            Path dir = Paths.get(System.getProperty("user.home"), ".config", "inkera", "3d");
            java.nio.file.Files.createDirectories(dir);
            File out = dir.resolve(sceneName + ".json").toFile();

            String modelName = loadedModelPath.isEmpty()
                ? "cube_lowpoly"
                : Paths.get(loadedModelPath).getFileName().toString();

            try (FileWriter fw = new FileWriter(out)) {
                fw.write("{\n");
                fw.write("  \"id\": \"" + UUID.randomUUID() + "\",\n");
                fw.write("  \"title\": \"" + sceneName.replace("\"", "\\\"") + "\",\n");
                fw.write("  \"model\": \"" + modelName.replace("\"", "\\\"") + "\",\n");
                fw.write("  \"modelPath\": \"" + loadedModelPath.replace("\\", "/").replace("\"", "\\\"") + "\",\n");
                fw.write("  \"rotX\": " + rotX + ",\n");
                fw.write("  \"rotY\": " + rotY + ",\n");
                fw.write("  \"rotZ\": " + rotZ + ",\n");
                fw.write("  \"scale\": " + scale + ",\n");
                fw.write("  \"fovDistance\": " + fovDistance + ",\n");
                fw.write("  \"creaseAngle\": " + creaseAngle + "\n");
                fw.write("}");
            }
            AppLogger.info("3D sahne kaydedildi: " + out.getAbsolutePath());
        } catch (IOException e) {
            AppLogger.error("3D sahne kaydedilemedi.", e);
        }
    }

    private void dispose() {
        try {
            if (destroyEngineMH != null && engineHandle != null) {
                destroyEngineMH.invokeExact(engineHandle);
                engineHandle = null;
            }
        } catch (Throwable ignored) {
        }
        if (arena != null) {
            arena.close();
            arena = null;
        }
    }
}
