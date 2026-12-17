package dev.orvex.paper;

import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermission;
import java.util.EnumSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.UUID;

final class ModerationJournal {
    private static final int MAX_RECORDS = 500;
    private final Gson gson = new Gson();
    private final Path path;
    private final Map<String, Entry> entries = new LinkedHashMap<>();

    ModerationJournal(Path path) {
        this.path = path;
    }

    synchronized boolean loadAndRecover() {
        try {
            Files.createDirectories(path.getParent());
            if (Files.exists(path)) {
                JsonArray stored = JsonParser.parseString(Files.readString(path)).getAsJsonArray();
                for (var element : stored) {
                    JsonObject item = element.getAsJsonObject();
                    String id = item.get("action_id").getAsString();
                    UUID.fromString(id);
                    String state = item.get("state").getAsString();
                    if (!"started".equals(state) && !"completed".equals(state)
                            && !"unknown".equals(state)) {
                        return false;
                    }
                    entries.put(id, new Entry(
                            state,
                            item.has("success") && !item.get("success").isJsonNull()
                                    ? item.get("success").getAsBoolean() : null,
                            item.has("result_code") && !item.get("result_code").isJsonNull()
                                    ? item.get("result_code").getAsString() : null,
                            item.has("message") && !item.get("message").isJsonNull()
                                    ? item.get("message").getAsString() : null,
                            item.has("outcome_unknown") && item.get("outcome_unknown").getAsBoolean(),
                            item.get("updated_at").getAsLong()));
                }
            }
            for (Map.Entry<String, Entry> item : entries.entrySet()) {
                if ("started".equals(item.getValue().state())) {
                    item.setValue(new Entry("unknown", false, "execution_unknown",
                            "Execution outcome is unknown after plugin restart. Action was not replayed.",
                            true, System.currentTimeMillis()));
                }
            }
            return persistLocked();
        } catch (IOException | RuntimeException exception) {
            return false;
        }
    }

    synchronized Entry get(String actionId) {
        return entries.get(actionId);
    }

    synchronized boolean begin(String actionId) {
        if (entries.containsKey(actionId)) return false;
        entries.put(actionId, new Entry("started", null, null, null, false,
                System.currentTimeMillis()));
        if (persistLocked()) return true;
        entries.remove(actionId);
        return false;
    }

    synchronized boolean complete(String actionId, boolean success, String resultCode,
            String message, boolean outcomeUnknown) {
        Entry previous = entries.get(actionId);
        if (previous == null) return false;
        Entry completed = new Entry(outcomeUnknown ? "unknown" : "completed",
                success, resultCode, message, outcomeUnknown, System.currentTimeMillis());
        entries.put(actionId, completed);
        if (persistLocked()) return true;
        entries.put(actionId, previous);
        return false;
    }

    private boolean persistLocked() {
        try {
            while (entries.size() > MAX_RECORDS) {
                String removable = entries.entrySet().stream()
                        .filter(item -> !"started".equals(item.getValue().state()))
                        .map(Map.Entry::getKey)
                        .findFirst().orElse(null);
                if (removable == null) break;
                entries.remove(removable);
            }

            JsonArray stored = new JsonArray();
            for (Map.Entry<String, Entry> item : entries.entrySet()) {
                Entry entry = item.getValue();
                JsonObject value = new JsonObject();
                value.addProperty("action_id", item.getKey());
                value.addProperty("state", entry.state());
                if (entry.success() == null) value.add("success", null);
                else value.addProperty("success", entry.success());
                if (entry.resultCode() == null) value.add("result_code", null);
                else value.addProperty("result_code", entry.resultCode());
                if (entry.message() == null) value.add("message", null);
                else value.addProperty("message", entry.message());
                value.addProperty("outcome_unknown", entry.outcomeUnknown());
                value.addProperty("updated_at", entry.updatedAt());
                stored.add(value);
            }

            byte[] bytes = gson.toJson(stored).getBytes(StandardCharsets.UTF_8);
            Path temporary = path.resolveSibling(path.getFileName() + ".tmp");
            try (FileChannel channel = FileChannel.open(temporary, StandardOpenOption.CREATE,
                    StandardOpenOption.TRUNCATE_EXISTING, StandardOpenOption.WRITE)) {
                ByteBuffer buffer = ByteBuffer.wrap(bytes);
                while (buffer.hasRemaining()) channel.write(buffer);
                channel.force(true);
            }
            try {
                Files.move(temporary, path, StandardCopyOption.ATOMIC_MOVE,
                        StandardCopyOption.REPLACE_EXISTING);
            } catch (AtomicMoveNotSupportedException exception) {
                Files.move(temporary, path, StandardCopyOption.REPLACE_EXISTING);
            }
            try {
                Files.setPosixFilePermissions(path, EnumSet.of(
                        PosixFilePermission.OWNER_READ, PosixFilePermission.OWNER_WRITE));
            } catch (UnsupportedOperationException ignored) {
                // POSIX permissions are unavailable on some filesystems.
            }
            return true;
        } catch (IOException exception) {
            return false;
        }
    }

    record Entry(String state, Boolean success, String resultCode, String message,
            boolean outcomeUnknown, long updatedAt) {
    }
}
