package com.inkera.ui.controllers;

import com.inkera.util.AppLogger;

import javafx.fxml.FXML;
import javafx.geometry.Pos;
import javafx.scene.control.Button;
import javafx.scene.control.ContextMenu;
import javafx.scene.control.Label;
import javafx.scene.control.MenuItem;
import javafx.scene.control.OverrunStyle;
import javafx.scene.control.TextField;
import javafx.scene.input.MouseButton;
import javafx.scene.input.MouseEvent;
import javafx.scene.layout.FlowPane;
import javafx.scene.layout.HBox;
import javafx.scene.layout.Priority;
import javafx.scene.layout.Region;
import javafx.scene.layout.StackPane;
import javafx.scene.layout.VBox;

import java.io.File;
import java.io.FileWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.UUID;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class ThreeDGalleryController {

    @FXML private FlowPane scenesFlowPane;
    @FXML private VBox newSceneCard;

    @FXML
    public void initialize() {
        if (newSceneCard != null) {
            newSceneCard.setOnMouseClicked(this::handleNewSceneClick);
        }
        loadScenesToUI();
    }

    private Path getThreeDStorageDir() {
        Path dir = Paths.get(System.getProperty("user.home"), ".config", "inkera", "3d");
        try {
            Files.createDirectories(dir);
        } catch (IOException e) {
            AppLogger.error("3D klasörü oluşturulamadı: " + dir, e);
        }
        return dir;
    }

    private void handleNewSceneClick(MouseEvent event) {
        if (event.getButton() != MouseButton.PRIMARY) {
            return;
        }
        AppLogger.info("Yeni 3D sahne penceresi açılıyor...");
        new ThreeDEditorWindow("Yeni_3D_Sahne", "", this::loadScenesToUI).show();
    }

    private void createSceneMetadata(String sceneName, String modelName) {
        Path storageDir = getThreeDStorageDir();
        String id = UUID.randomUUID().toString();
        File jsonFile = storageDir.resolve(sceneName + ".json").toFile();

        try (FileWriter writer = new FileWriter(jsonFile)) {
            writer.write("{\n");
            writer.write("  \"id\": \"" + id + "\",\n");
            writer.write("  \"title\": \"" + sceneName + "\",\n");
            writer.write("  \"model\": \"" + modelName + "\",\n");
            writer.write("  \"createdAt\": " + System.currentTimeMillis() + "\n");
            writer.write("}");
            AppLogger.info("3D sahne kaydı oluşturuldu: " + jsonFile.getAbsolutePath());
        } catch (IOException e) {
            AppLogger.error("3D sahne kaydı yazılamadı.", e);
        }
    }

    private void loadScenesToUI() {
        scenesFlowPane.getChildren().clear();
        if (newSceneCard != null) {
            scenesFlowPane.getChildren().add(newSceneCard);
        }

        File dir = getThreeDStorageDir().toFile();
        File[] files = dir.listFiles((d, name) -> name.endsWith(".json"));
        if (files == null) return;

        for (File file : files) {
            try {
                String content = Files.readString(file.toPath());
                String title = extractJsonString(content, "title");
                String model = extractJsonString(content, "model");
                String modelPath = extractJsonString(content, "modelPath");
                if (title.isEmpty()) title = file.getName().replaceFirst("\\.json$", "");
                if (model.isEmpty()) model = "lowpoly";

                scenesFlowPane.getChildren().add(createSceneCard(file, title, model, modelPath));
            } catch (IOException e) {
                AppLogger.error("3D sahne dosyası okunamadı: " + file.getAbsolutePath(), e);
            }
        }
    }

    private VBox createSceneCard(File file, String title, String model, String modelPath) {
        VBox card = new VBox(12);
        card.getStyleClass().add("manga-card");
        card.setStyle("-fx-alignment: top-center;");

        StackPane cover = new StackPane();
        cover.getStyleClass().add("manga-card-cover");
        cover.setPrefSize(230, 230);
        cover.setMinSize(230, 230);
        cover.setMaxSize(230, 230);
        cover.setStyle("-fx-min-height: 230px; -fx-max-height: 230px;");

        Label badge = new Label("3D");
        badge.setStyle("-fx-text-fill: #fdb547; -fx-font-size: 28px; -fx-font-weight: bold;");
        cover.getChildren().add(badge);

        VBox infoBox = new VBox(4);
        infoBox.setStyle("-fx-alignment: center;");

        Label titleLabel = new Label(title);
        titleLabel.getStyleClass().add("manga-title");
        titleLabel.setMaxWidth(200);
        titleLabel.setWrapText(false);
        titleLabel.setTextOverrun(OverrunStyle.ELLIPSIS);

        Label subLabel = new Label("Model: " + model);
        subLabel.setStyle("-fx-text-fill: #888; -fx-font-size: 11px;");
        subLabel.setMaxWidth(200);
        subLabel.setWrapText(false);
        subLabel.setTextOverrun(OverrunStyle.ELLIPSIS);

        infoBox.getChildren().addAll(titleLabel, subLabel);
        card.getChildren().addAll(cover, infoBox);

        ContextMenu menu = new ContextMenu();
        MenuItem deleteItem = new MenuItem("🗑 Sahneyi Sil");
        deleteItem.setStyle("-fx-text-fill: #ff5252; -fx-font-weight: bold;");
        deleteItem.setOnAction(e -> {
            if (file.delete()) {
                AppLogger.info("3D sahne silindi: " + file.getAbsolutePath());
                loadScenesToUI();
            }
        });
        menu.getItems().add(deleteItem);

        card.setOnContextMenuRequested(e -> menu.show(card, e.getScreenX(), e.getScreenY()));
        card.setOnMouseClicked(e -> {
            if (e.getButton() == MouseButton.PRIMARY) {
                AppLogger.info("3D sahne açılıyor -> '" + title + "'");
                new ThreeDEditorWindow(title, modelPath, this::loadScenesToUI).show();
            }
        });

        return card;
    }

    private String extractJsonString(String content, String key) {
        Matcher m = Pattern.compile("\"" + key + "\"\\s*:\\s*\"([^\"]+)\"").matcher(content);
        return m.find() ? m.group(1) : "";
    }
}
