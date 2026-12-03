package com.inkera.ui.controllers;

import com.inkera.util.AppLogger;

import javafx.fxml.FXML;
import javafx.scene.control.Button;
import javafx.scene.control.ContextMenu;
import javafx.scene.control.Label;
import javafx.scene.control.MenuItem;
import javafx.scene.control.OverrunStyle;
import javafx.scene.control.TextInputDialog;
import javafx.scene.input.MouseButton;
import javafx.scene.input.MouseEvent;
import javafx.scene.layout.FlowPane;
import javafx.scene.layout.StackPane;
import javafx.scene.layout.VBox;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Comparator;

public class ThreeDGalleryController {

    @FXML private FlowPane scenesFlowPane;
    @FXML private VBox newSceneCard;
    @FXML private Button backFolderBtn;
    @FXML private Button newFolderBtn;
    @FXML private Label pathLabel;

    private Path rootDir;
    private Path currentDir;

    @FXML
    public void initialize() {
        rootDir = Paths.get(System.getProperty("user.home"), ".config", "inkera", "3d");
        try {
            Files.createDirectories(rootDir);
        } catch (IOException e) {
            AppLogger.error("3D klasörü oluşturulamadı: " + rootDir, e);
        }
        currentDir = rootDir;

        if (newSceneCard != null) {
            newSceneCard.setOnMouseClicked(this::handleNewSceneClick);
        }
        if (backFolderBtn != null) {
            backFolderBtn.setOnAction(e -> navigateUp());
        }
        if (newFolderBtn != null) {
            newFolderBtn.setOnAction(e -> handleCreateFolder());
        }

        loadScenesToUI();
    }

    private void handleNewSceneClick(MouseEvent event) {
        if (event.getButton() != MouseButton.PRIMARY) {
            return;
        }
        AppLogger.info("Yeni 3D sahne penceresi açılıyor -> Klasör: " + currentDir);
        new ThreeDEditorWindow("Yeni_3D_Sahne", currentDir, null, this::loadScenesToUI).show();
    }

    private void navigateUp() {
        if (currentDir != null && !currentDir.equals(rootDir) && currentDir.getParent() != null) {
            currentDir = currentDir.getParent();
            loadScenesToUI();
        }
    }

    private void handleCreateFolder() {
        TextInputDialog dialog = new TextInputDialog("Yeni_Grup");
        dialog.setTitle("Yeni 3D Klasörü");
        dialog.setHeaderText("Senaryo veya model grubu için klasör adı girin:");
        dialog.setContentText("Klasör Adı:");
        dialog.showAndWait().ifPresent(rawName -> {
            String clean = rawName.trim().replaceAll("[/\\\\]", "_");
            if (clean.isEmpty()) return;
            Path newDir = currentDir.resolve(clean);
            try {
                Files.createDirectories(newDir);
                AppLogger.info("3D klasörü oluşturuldu: " + newDir);
                loadScenesToUI();
            } catch (IOException e) {
                AppLogger.error("3D klasörü oluşturulamadı: " + newDir, e);
            }
        });
    }

    private void loadScenesToUI() {
        scenesFlowPane.getChildren().clear();
        if (newSceneCard != null) {
            scenesFlowPane.getChildren().add(newSceneCard);
        }

        boolean isRoot = currentDir.equals(rootDir);
        if (backFolderBtn != null) {
            backFolderBtn.setVisible(!isRoot);
            backFolderBtn.setManaged(!isRoot);
        }
        if (pathLabel != null) {
            String rel = isRoot ? "/" : "/" + rootDir.relativize(currentDir).toString().replace("\\", "/");
            pathLabel.setText("Klasör: " + rel);
        }

        File[] entries = currentDir.toFile().listFiles();
        if (entries == null) return;

        // Önce klasörler, sonra .ink3d dosyaları (alfabetik)
        Arrays.sort(entries, Comparator
            .comparing((File f) -> !f.isDirectory())
            .thenComparing(f -> f.getName().toLowerCase()));

        for (File entry : entries) {
            if (entry.isDirectory()) {
                scenesFlowPane.getChildren().add(createFolderCard(entry));
            } else if (entry.getName().toLowerCase().endsWith(".ink3d")) {
                scenesFlowPane.getChildren().add(createSceneCard(entry));
            }
        }
    }

    private VBox createFolderCard(File folder) {
        VBox card = new VBox(12);
        card.getStyleClass().add("manga-card");
        card.setStyle("-fx-alignment: top-center;");

        StackPane cover = new StackPane();
        cover.getStyleClass().add("manga-card-cover");
        cover.setPrefSize(230, 230);
        cover.setMinSize(230, 230);
        cover.setMaxSize(230, 230);
        cover.setStyle("-fx-min-height: 230px; -fx-max-height: 230px; -fx-background-color: #2c2d30;");

        Label badge = new Label("📁");
        badge.setStyle("-fx-font-size: 48px;");
        cover.getChildren().add(badge);

        VBox infoBox = new VBox(4);
        infoBox.setStyle("-fx-alignment: center;");

        Label titleLabel = new Label(folder.getName());
        titleLabel.getStyleClass().add("manga-title");
        titleLabel.setMaxWidth(200);
        titleLabel.setTextOverrun(OverrunStyle.ELLIPSIS);

        File[] children = folder.listFiles((d, name) -> name.toLowerCase().endsWith(".ink3d") || new File(d, name).isDirectory());
        int count = children != null ? children.length : 0;
        Label subLabel = new Label(count + " öğe");
        subLabel.setStyle("-fx-text-fill: #888; -fx-font-size: 11px;");

        infoBox.getChildren().addAll(titleLabel, subLabel);
        card.getChildren().addAll(cover, infoBox);

        ContextMenu menu = new ContextMenu();
        MenuItem deleteItem = new MenuItem("🗑 Klasörü Sil");
        deleteItem.setStyle("-fx-text-fill: #ff5252; -fx-font-weight: bold;");
        deleteItem.setOnAction(e -> {
            deleteRecursive(folder);
            loadScenesToUI();
        });
        menu.getItems().add(deleteItem);

        card.setOnContextMenuRequested(e -> menu.show(card, e.getScreenX(), e.getScreenY()));
        card.setOnMouseClicked(e -> {
            if (e.getButton() == MouseButton.PRIMARY) {
                currentDir = folder.toPath();
                loadScenesToUI();
            }
        });

        return card;
    }

    private VBox createSceneCard(File i3dFile) {
        String title = i3dFile.getName().replaceFirst("(?i)\\.ink3d$", "");

        VBox card = new VBox(12);
        card.getStyleClass().add("manga-card");
        card.setStyle("-fx-alignment: top-center;");

        StackPane cover = new StackPane();
        cover.getStyleClass().add("manga-card-cover");
        cover.setPrefSize(230, 230);
        cover.setMinSize(230, 230);
        cover.setMaxSize(230, 230);
        cover.setStyle("-fx-min-height: 230px; -fx-max-height: 230px;");

        Label badge = new Label("INK3D");
        badge.setStyle("-fx-text-fill: #fdb547; -fx-font-size: 28px; -fx-font-weight: bold;");
        cover.getChildren().add(badge);

        VBox infoBox = new VBox(4);
        infoBox.setStyle("-fx-alignment: center;");

        Label titleLabel = new Label(title);
        titleLabel.getStyleClass().add("manga-title");
        titleLabel.setMaxWidth(200);
        titleLabel.setTextOverrun(OverrunStyle.ELLIPSIS);

        long kb = Math.max(1, i3dFile.length() / 1024);
        Label subLabel = new Label("Binary .ink3d • " + kb + " KB");
        subLabel.setStyle("-fx-text-fill: #888; -fx-font-size: 11px;");

        infoBox.getChildren().addAll(titleLabel, subLabel);
        card.getChildren().addAll(cover, infoBox);

        ContextMenu menu = new ContextMenu();
        MenuItem deleteItem = new MenuItem("🗑 Sahneyi Sil");
        deleteItem.setStyle("-fx-text-fill: #ff5252; -fx-font-weight: bold;");
        deleteItem.setOnAction(e -> {
            if (i3dFile.delete()) {
                AppLogger.info("3D sahne silindi: " + i3dFile.getAbsolutePath());
                loadScenesToUI();
            }
        });
        menu.getItems().add(deleteItem);

        card.setOnContextMenuRequested(e -> menu.show(card, e.getScreenX(), e.getScreenY()));
        card.setOnMouseClicked(e -> {
            if (e.getButton() == MouseButton.PRIMARY) {
                AppLogger.info("Binary .ink3d sahnesi açılıyor -> '" + title + "'");
                new ThreeDEditorWindow(title, currentDir, i3dFile.toPath(), this::loadScenesToUI).show();
            }
        });

        return card;
    }

    private void deleteRecursive(File target) {
        if (target.isDirectory()) {
            File[] children = target.listFiles();
            if (children != null) {
                for (File c : children) {
                    deleteRecursive(c);
                }
            }
        }
        target.delete();
    }
}
