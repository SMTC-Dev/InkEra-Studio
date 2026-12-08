package com.inkera.services;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.inkera.util.AppLogger;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Stream;

public class BrushService {

    public static class BrushPreset {
        public String name = "G-Pen Classic";
        public String category = "Inking";
        public String tip = "procedural:round";
        public int size = 6;
        public float minSizeRatio = 0.15f;
        public float hardness = 0.92f;
        public float spacing = 0.10f;
        public float opacity = 1.0f;
        public float grain = 0.0f;
        public float speedSensitivity = 0.12f;

        public BrushPreset() {}

        public BrushPreset(
            String name, String category, int size, float minSizeRatio,
            float hardness, float spacing, float opacity, float grain, float speedSensitivity
        ) {
            this.name = name;
            this.category = category;
            this.size = size;
            this.minSizeRatio = minSizeRatio;
            this.hardness = hardness;
            this.spacing = spacing;
            this.opacity = opacity;
            this.grain = grain;
            this.speedSensitivity = speedSensitivity;
        }

        @Override
        public String toString() {
            return "[" + category + "] " + name;
        }
    }

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

    public static Path getPresetsDir() {
        return Paths.get(System.getProperty("user.home"), ".config", "inkera", "brushes", "presets");
    }

    public static Path getTipsDir() {
        return Paths.get(System.getProperty("user.home"), ".config", "inkera", "brushes", "tips");
    }

    public static List<BrushPreset> loadAllPresets() {
        Path presetsDir = getPresetsDir();
        try {
            Files.createDirectories(presetsDir);
            Files.createDirectories(getTipsDir());
        } catch (IOException e) {
            AppLogger.error("Fırça klasörleri oluşturulamadı.", e);
        }

        List<BrushPreset> loaded = scanPresets(presetsDir);
        if (loaded.isEmpty()) {
            seedDefaultPresets(presetsDir);
            loaded = scanPresets(presetsDir);
        }

        loaded.sort(Comparator.comparing((BrushPreset b) -> b.category).thenComparing(b -> b.name));
        return loaded;
    }

    private static List<BrushPreset> scanPresets(Path presetsDir) {
        List<BrushPreset> list = new ArrayList<>();
        try (Stream<Path> walk = Files.walk(presetsDir)) {
            walk.filter(Files::isRegularFile)
                .filter(p -> p.getFileName().toString().toLowerCase().endsWith(".inkbrush"))
                .forEach(p -> {
                    try (Reader r = Files.newBufferedReader(p)) {
                        BrushPreset preset = GSON.fromJson(r, BrushPreset.class);
                        if (preset != null && preset.name != null) {
                            list.add(preset);
                        }
                    } catch (Exception e) {
                        AppLogger.warn("Fırça dosyası okunamadı: " + p + " (" + e.getMessage() + ")");
                    }
                });
        } catch (IOException e) {
            AppLogger.error("Fırça klasörü taranamadı: " + presetsDir, e);
        }
        return list;
    }

    private static void seedDefaultPresets(Path presetsDir) {
        List<BrushPreset> defaults = List.of(
            new BrushPreset("G-Pen Classic", "Inking", 6, 0.12f, 0.95f, 0.08f, 1.0f, 0.0f, 0.14f),
            new BrushPreset("Maru-Pen İnce", "Inking", 3, 0.10f, 0.98f, 0.06f, 1.0f, 0.0f, 0.18f),
            new BrushPreset("Kurşun Kalem 2B", "Sketch", 8, 0.35f, 0.60f, 0.10f, 0.65f, 0.45f, 0.06f),
            new BrushPreset("Kömür (Charcoal)", "Sketch", 18, 0.30f, 0.45f, 0.12f, 0.80f, 0.70f, 0.05f),
            new BrushPreset("Yumuşak Fırça", "Shading", 35, 0.50f, 0.10f, 0.15f, 0.35f, 0.0f, 0.03f)
        );

        for (BrushPreset preset : defaults) {
            savePreset(preset);
        }
        AppLogger.info("Varsayılan .inkbrush fırçaları oluşturuldu: " + presetsDir);
    }

    public static void savePreset(BrushPreset preset) {
        try {
            String safeCat = preset.category.replaceAll("[^a-zA-Z0-9_-]", "_");
            String safeName = preset.name.toLowerCase().replaceAll("[^a-z0-9_-]", "_");
            Path catDir = getPresetsDir().resolve(safeCat);
            Files.createDirectories(catDir);
            Path outFile = catDir.resolve(safeName + ".inkbrush");
            try (Writer w = Files.newBufferedWriter(outFile)) {
                GSON.toJson(preset, w);
            }
        } catch (IOException e) {
            AppLogger.error("Fırça kaydedilemedi: " + preset.name, e);
        }
    }
}
