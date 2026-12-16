package dev.orvex.paper;

import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import org.bukkit.Bukkit;
import org.bukkit.BanList;
import org.bukkit.ban.ProfileBanList;
import org.bukkit.profile.PlayerProfile;
import org.bukkit.command.ConsoleCommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.plugin.java.JavaPlugin;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.ComponentLike;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;
import org.bukkit.scheduler.BukkitTask;

import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Proxy;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.nio.channels.FileChannel;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.nio.file.attribute.PosixFilePermission;
import java.time.Duration;
import java.time.Instant;
import java.time.OffsetDateTime;
import java.util.EnumSet;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ThreadLocalRandom;
import java.util.concurrent.atomic.AtomicBoolean;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.core.Appender;
import org.apache.logging.log4j.core.LogEvent;
import org.apache.logging.log4j.core.LoggerContext;
import org.apache.logging.log4j.core.appender.AbstractAppender;
import org.apache.logging.log4j.core.config.Property;
import java.util.regex.Pattern;

public final class OrvexPlugin extends JavaPlugin implements Listener {
    private static final int PROTOCOL_VERSION = 1;
    private static final String MODERATION_BAN_SOURCE = "ORVEX";
    private static final int MAX_LOG_QUEUE = 500;
    private static final int MAX_LOG_BATCH = 20;
    private static final int MAX_PLAYER_SNAPSHOT_SIZE = 200;
    private static final Pattern CHAT_LINE = Pattern.compile("^(?:\\[[^\\]]+\\]\\s*)?(?:<[^>]{1,16}>|[A-Za-z0-9_]{1,16}:)\\s.*$");
    private static final Pattern IPV4 = Pattern.compile("(?<![\\w])(?:\\d{1,3}\\.){3}\\d{1,3}(?![\\w])");
    private static final Pattern SECRET = Pattern.compile("(?i)(token|password|secret|credential|authorization|api[_-]?key)(\\s*[:=]\\s*)([^\\s,;]+)");

    private final Gson gson = new Gson();
    private final AtomicBoolean connecting = new AtomicBoolean(false);
    private final Map<String, CommandRecord> commandJournal = new LinkedHashMap<>();
    private final ArrayDeque<ServerLogEntry> logQueue = new ArrayDeque<>();
    private final Object logQueueLock = new Object();
    private final ThreadLocal<CommandOutput> activeCommandOutput = new ThreadLocal<>();
    private Path commandJournalPath;
    private ModerationJournal moderationJournal;
    private volatile boolean moderationJournalLoaded;
    private Appender serverLogAppender;
    private LoggerContext serverLogContext;
    private BukkitTask logTask;
    private BukkitTask playerSnapshotTask;
    private JsonObject pendingLogBatch;
    private List<String> pendingLogEventIds = List.of();
    private long lastLogBatchSentAt;

    private HttpClient httpClient;
    private String apiBase;
    private String serverId;
    private String credential;
    private volatile WebSocket socket;
    private volatile boolean welcomeReceived;
    private BukkitTask heartbeatTask;
    private int reconnectAttempts;
    private final AtomicBoolean reconnectScheduled = new AtomicBoolean(false);
    private volatile boolean stopping;

    @Override
    public void onEnable() {
        saveDefaultConfig();
        getServer().getPluginManager().registerEvents(this, this);
        apiBase = getConfig().getString("api-url", "").trim().replaceAll("/+$", "");
        serverId = getConfig().getString("server-id", "").trim();
        credential = getConfig().getString("credential", "").trim();
        String pairingToken = getConfig().getString("pairing-token", "").trim();
        restrictConfigFile();
        installLogCapture();
        commandJournalPath = getDataFolder().toPath().resolve("command-journal.json");
        if (!loadCommandJournal()) {
            getLogger().severe("Command journal could not be loaded safely. Remote command execution is disabled.");
        }
        moderationJournal = new ModerationJournal(getDataFolder().toPath().resolve("moderation-journal.json"));
        moderationJournalLoaded = moderationJournal.loadAndRecover();
        if (!moderationJournalLoaded) {
            getLogger().severe("Moderation journal could not be loaded safely. Remote moderation is disabled.");
        }

        if (!validApiBase(apiBase)) {
            getLogger().severe("Set api-url to an HTTPS ORVEX API URL (HTTP is allowed only for localhost development).");
            getServer().getPluginManager().disablePlugin(this);
            return;
        }

        httpClient = HttpClient.newBuilder()
                .connectTimeout(Duration.ofSeconds(10))
                .build();

        if (credential.isEmpty()) {
            if (pairingToken.isEmpty()) {
                getLogger().severe("No server credential or pairing token is configured. Add a one-time pairing token in config.yml.");
                getServer().getPluginManager().disablePlugin(this);
                return;
            }
            CompletableFutureRunner.run(this, () -> pairAndConnect(pairingToken));
        } else {
            connect();
        }
    }

    private static boolean validApiBase(String value) {
        try {
            URI uri = URI.create(value);
            if (uri.getHost() == null || (uri.getRawPath() != null && !uri.getRawPath().isEmpty() && !"/".equals(uri.getRawPath())) || uri.getUserInfo() != null
                    || uri.getQuery() != null || uri.getFragment() != null) {
                return false;
            }
            if ("https".equalsIgnoreCase(uri.getScheme())) {
                return true;
            }
            return "http".equalsIgnoreCase(uri.getScheme())
                    && ("localhost".equalsIgnoreCase(uri.getHost())
                    || "127.0.0.1".equals(uri.getHost())
                    || "::1".equals(uri.getHost()));
        } catch (IllegalArgumentException exception) {
            return false;
        }
    }

    private void pairAndConnect(String pairingToken) {
        try {
            JsonObject body = new JsonObject();
            body.addProperty("pairing_token", pairingToken);
            HttpRequest request = HttpRequest.newBuilder(apiUri("/api/v1/agent/pair"))
                    .timeout(Duration.ofSeconds(15))
                    .header("Accept", "application/json")
                    .header("Content-Type", "application/json")
                    .POST(HttpRequest.BodyPublishers.ofString(gson.toJson(body)))
                    .build();
            HttpResponse<String> response = httpClient.send(request, HttpResponse.BodyHandlers.ofString());
            if (response.statusCode() != 200) {
                getLogger().severe("Pairing failed with HTTP " + response.statusCode() + ". Generate a new token in the ORVEX dashboard.");
                return;
            }

            JsonObject result = gson.fromJson(response.body(), JsonObject.class);
            String receivedServerId = result.get("server_id").getAsString();
            String receivedCredential = result.get("credential").getAsString();
            int protocolVersion = result.get("protocol_version").getAsInt();
            if (protocolVersion != PROTOCOL_VERSION
                    || receivedCredential.length() != 64 || receivedServerId.isBlank()) {
                getLogger().severe("ORVEX returned an invalid pairing response.");
                return;
            }

            getServer().getScheduler().runTask(this, () -> {
                serverId = receivedServerId;
                credential = receivedCredential;
                getConfig().set("server-id", serverId);
                getConfig().set("credential", credential);
                getConfig().set("pairing-token", "");
                saveConfig();
                restrictConfigFile();
                getLogger().info("Paper server paired with ORVEX. The one-time pairing token has been cleared.");
                connect();
            });
        } catch (InterruptedException exception) {
            Thread.currentThread().interrupt();
            getLogger().severe("ORVEX pairing was interrupted.");
        } catch (IOException | RuntimeException exception) {
            getLogger().severe("ORVEX pairing request failed: " + exception.getClass().getSimpleName());
        }
    }

    private URI apiUri(String path) {
        return URI.create(apiBase + path);
    }

    private URI websocketUri() {
        URI base = URI.create(apiBase);
        String scheme = "https".equalsIgnoreCase(base.getScheme()) ? "wss://" : "ws://";
        return URI.create(scheme + base.getRawAuthority() + "/api/v1/agent/connect");
    }

    private void connect() {
        if (stopping || credential == null || credential.isBlank()
                || !connecting.compareAndSet(false, true)) {
            return;
        }

        httpClient.newWebSocketBuilder()
                .connectTimeout(Duration.ofSeconds(10))
                .header("Authorization", "Bearer " + credential)
                .buildAsync(websocketUri(), new AgentListener())
                .whenComplete((connected, error) -> {
                    connecting.set(false);
                    if (error != null && !stopping) {
                        getLogger().warning("ORVEX connection failed. Reconnecting with backoff.");
                        scheduleReconnect();
                    } else if (connected != null) {
                        socket = connected;
                    }
                });
    }

    private void sendHello(WebSocket webSocket) {
        JsonObject payload = new JsonObject();
        payload.addProperty("plugin_version", getDescription().getVersion());
        payload.addProperty("paper_version", Bukkit.getVersion());
        payload.addProperty("minecraft_version", Bukkit.getBukkitVersion().split("-")[0]);
        payload.addProperty("java_version", System.getProperty("java.version", "unknown"));
        JsonArray capabilities = new JsonArray();
        capabilities.add("heartbeat");
        capabilities.add("server.status");
        capabilities.add("commands.execute");
        capabilities.add("server.logs");
        capabilities.add("players.snapshot");
        capabilities.add("player.moderation");
        payload.add("capabilities", capabilities);
        sendEnvelope(webSocket, "hello", payload);
    }

    private void startHeartbeat(int intervalSeconds) {
        if (intervalSeconds < 5 || intervalSeconds > 60 || stopping) {
            throw new IllegalArgumentException("Invalid heartbeat interval from ORVEX.");
        }
        getServer().getScheduler().runTask(this, () -> {
            if (!welcomeReceived || stopping) {
                return;
            }
            if (heartbeatTask != null) {
                heartbeatTask.cancel();
            }
            long intervalTicks = intervalSeconds * 20L;
            heartbeatTask = getServer().getScheduler().runTaskTimer(
                    this,
                    this::sendHeartbeatAndStatus,
                    intervalTicks,
                    intervalTicks
            );
            if (logTask != null) {
                logTask.cancel();
            }
            logTask = getServer().getScheduler().runTaskTimerAsynchronously(
                    this,
                    this::sendPendingLogs,
                    20L,
                    20L
            );
            sendPlayerSnapshot();
        });
    }

    private void stopHeartbeat() {
        welcomeReceived = false;
        if (heartbeatTask != null) {
            heartbeatTask.cancel();
            heartbeatTask = null;
        }
        if (logTask != null) {
            logTask.cancel();
            logTask = null;
        }
        if (playerSnapshotTask != null) {
            playerSnapshotTask.cancel();
            playerSnapshotTask = null;
        }
    }

    private void handleServerMessage(WebSocket webSocket, String text) {
        try {
            JsonObject envelope = JsonParser.parseString(text).getAsJsonObject();
            if (!envelope.has("protocol_version")
                    || envelope.get("protocol_version").getAsInt() != PROTOCOL_VERSION
                    || !envelope.has("message_type")
                    || !envelope.get("message_type").isJsonPrimitive()
                    || !envelope.has("payload")
                    || !envelope.get("payload").isJsonObject()) {
                rejectProtocolMessage(webSocket, "invalid protocol envelope");
                return;
            }

            String messageType = envelope.get("message_type").getAsString();
            JsonObject payload = envelope.getAsJsonObject("payload");
            if ("welcome".equals(messageType)) {
                if (!payload.has("server_id")
                        || !serverId.equals(payload.get("server_id").getAsString())
                        || !payload.has("heartbeat_interval_seconds")) {
                    rejectProtocolMessage(webSocket, "invalid welcome message");
                    return;
                }
                int interval = payload.get("heartbeat_interval_seconds").getAsInt();
                if (interval < 5 || interval > 60) {
                    rejectProtocolMessage(webSocket, "unsupported heartbeat interval");
                    return;
                }
                welcomeReceived = true;
                reconnectAttempts = 0;
                getLogger().info("ORVEX protocol handshake completed.");
                startHeartbeat(interval);
                return;
            }

            if ("players.snapshot.ack".equals(messageType)) {
                if (!welcomeReceived || !payload.has("snapshot_id")) {
                    rejectProtocolMessage(webSocket, "invalid player snapshot acknowledgement");
                    return;
                }
                UUID.fromString(payload.get("snapshot_id").getAsString());
                return;
            }

            if ("server.logs.ack".equals(messageType)) {
                if (!welcomeReceived || !payload.has("batch_id")) {
                    rejectProtocolMessage(webSocket, "invalid server logs acknowledgement");
                    return;
                }
                String batchId = payload.get("batch_id").getAsString();
                synchronized (logQueueLock) {
                    if (pendingLogBatch != null
                            && pendingLogBatch.get("batch_id").getAsString().equals(batchId)) {
                        Set<String> acknowledged = new HashSet<>(pendingLogEventIds);
                        logQueue.removeIf(entry -> acknowledged.contains(entry.eventId()));
                        pendingLogBatch = null;
                        pendingLogEventIds = List.of();
                        lastLogBatchSentAt = 0L;
                    }
                }
                return;
            }

            if ("player.moderation.execute".equals(messageType)) {
                if (!moderationJournalLoaded || moderationJournal == null) {
                    rejectProtocolMessage(webSocket, "moderation journal unavailable");
                    return;
                }
                executeModerationAction(webSocket, payload);
                return;
            }

            if ("command.execute".equals(messageType)) {
                if (commandJournalPath == null || commandJournalPath.toFile().exists() && commandJournal.isEmpty() && !journalLoaded) {
                    rejectProtocolMessage(webSocket, "command journal unavailable");
                    return;
                }
                executeServerCommand(webSocket, payload);
                return;
            }

            if (!welcomeReceived || !("heartbeat.ack".equals(messageType)
                    || "server.status.ack".equals(messageType)
                    || "players.snapshot.ack".equals(messageType))) {
                rejectProtocolMessage(webSocket, "unexpected server message");
            }
        } catch (RuntimeException exception) {
            rejectProtocolMessage(webSocket, "malformed server message");
        }
    }

    private volatile boolean journalLoaded;

    private boolean loadCommandJournal() {
        try {
            Files.createDirectories(commandJournalPath.getParent());
            if (Files.exists(commandJournalPath)) {
                JsonArray entries = JsonParser.parseString(Files.readString(commandJournalPath)).getAsJsonArray();
                synchronized (commandJournal) {
                    for (var element : entries) {
                        JsonObject item = element.getAsJsonObject();
                        String id = item.get("command_id").getAsString();
                        UUID.fromString(id);
                        commandJournal.put(id, new CommandRecord(
                                item.get("state").getAsString(),
                                item.has("success") && !item.get("success").isJsonNull() ? item.get("success").getAsBoolean() : null,
                                item.has("message") && !item.get("message").isJsonNull() ? item.get("message").getAsString() : null,
                                item.has("output") && !item.get("output").isJsonNull() ? item.get("output").getAsString() : null,
                                item.has("output_truncated") && item.get("output_truncated").getAsBoolean(),
                                item.get("updated_at").getAsLong()));
                    }
                }
            }
            // A command marked started before a process crash is never replayed.
            synchronized (commandJournal) {
                for (Map.Entry<String, CommandRecord> entry : commandJournal.entrySet()) {
                    if ("started".equals(entry.getValue().state)) {
                        entry.setValue(new CommandRecord("unknown", false,
                                "Execution outcome unknown after plugin restart. Command was not replayed.",
                                entry.getValue().output, entry.getValue().outputTruncated,
                                System.currentTimeMillis()));
                    }
                }
                persistCommandJournalLocked();
            }
            journalLoaded = true;
            return true;
        } catch (IOException | RuntimeException exception) {
            getLogger().severe("Command journal load failed: " + exception.getClass().getSimpleName());
            return false;
        }
    }

    private boolean persistCommandJournalLocked() {
        try {
            while (commandJournal.size() > 500) {
                String removable = commandJournal.entrySet().stream()
                        .filter(entry -> !"started".equals(entry.getValue().state))
                        .map(Map.Entry::getKey)
                        .findFirst()
                        .orElse(null);
                if (removable == null) break;
                commandJournal.remove(removable);
            }
            JsonArray entries = new JsonArray();
            for (Map.Entry<String, CommandRecord> entry : commandJournal.entrySet()) {
                JsonObject item = new JsonObject();
                item.addProperty("command_id", entry.getKey());
                item.addProperty("state", entry.getValue().state);
                if (entry.getValue().success == null) item.add("success", null);
                else item.addProperty("success", entry.getValue().success);
                if (entry.getValue().message == null) item.add("message", null);
                else item.addProperty("message", entry.getValue().message);
                if (entry.getValue().output == null) item.add("output", null);
                else item.addProperty("output", entry.getValue().output);
                item.addProperty("output_truncated", entry.getValue().outputTruncated);
                item.addProperty("updated_at", entry.getValue().updatedAt);
                entries.add(item);
            }
            byte[] bytes = gson.toJson(entries).getBytes(StandardCharsets.UTF_8);
            Path temporary = commandJournalPath.resolveSibling("command-journal.json.tmp");
            try (FileChannel channel = FileChannel.open(temporary, StandardOpenOption.CREATE,
                    StandardOpenOption.TRUNCATE_EXISTING, StandardOpenOption.WRITE)) {
                ByteBuffer buffer = ByteBuffer.wrap(bytes);
                while (buffer.hasRemaining()) channel.write(buffer);
                channel.force(true);
            }
            try {
                Files.move(temporary, commandJournalPath, StandardCopyOption.ATOMIC_MOVE,
                        StandardCopyOption.REPLACE_EXISTING);
            } catch (java.nio.file.AtomicMoveNotSupportedException exception) {
                Files.move(temporary, commandJournalPath, StandardCopyOption.REPLACE_EXISTING);
            }
            try {
                Files.setPosixFilePermissions(commandJournalPath, EnumSet.of(
                        PosixFilePermission.OWNER_READ, PosixFilePermission.OWNER_WRITE));
            } catch (UnsupportedOperationException ignored) {
                // Windows filesystems do not expose POSIX permissions.
            }
            return true;
        } catch (IOException exception) {
            getLogger().severe("Command journal write failed: " + exception.getClass().getSimpleName());
            return false;
        }
    }

    private void executeModerationAction(WebSocket webSocket, JsonObject payload) {
        if (!payload.has("action_id") || !payload.has("action")
                || !payload.has("player_uuid")
                || !payload.get("action_id").isJsonPrimitive()
                || !payload.get("action").isJsonPrimitive()
                || !payload.get("player_uuid").isJsonPrimitive()) {
            rejectProtocolMessage(webSocket, "invalid moderation action payload");
            return;
        }

        final String actionId;
        final String action;
        final UUID playerUuid;
        final String reason;
        final Instant expiresAt;
        final Instant deliveryExpiresAt;
        try {
            actionId = payload.get("action_id").getAsString();
            UUID.fromString(actionId);
            action = payload.get("action").getAsString();
            playerUuid = UUID.fromString(payload.get("player_uuid").getAsString());
            reason = payload.has("reason") && !payload.get("reason").isJsonNull()
                    ? payload.get("reason").getAsString() : null;
            if (payload.has("expires_at") && !payload.get("expires_at").isJsonNull()) {
                expiresAt = OffsetDateTime.parse(payload.get("expires_at").getAsString()).toInstant();
            } else {
                expiresAt = null;
            }
            if (!payload.has("delivery_expires_at")
                    || payload.get("delivery_expires_at").isJsonNull()) {
                throw new IllegalArgumentException("Missing delivery deadline");
            }
            deliveryExpiresAt = OffsetDateTime.parse(
                    payload.get("delivery_expires_at").getAsString()).toInstant();
        } catch (RuntimeException exception) {
            rejectProtocolMessage(webSocket, "malformed moderation action");
            return;
        }

        if (!("kick".equals(action) || "ban".equals(action) || "unban".equals(action))
                || (("kick".equals(action) || "ban".equals(action))
                    && (reason == null || reason.isBlank()))
                || (reason != null && (reason.length() > 256
                    || reason.chars().anyMatch(Character::isISOControl)))
                || (!"ban".equals(action) && expiresAt != null)
                || (expiresAt != null && (!expiresAt.isAfter(Instant.now())
                    || expiresAt.isAfter(Instant.now().plus(Duration.ofDays(3650)))))) {
            rejectProtocolMessage(webSocket, "invalid moderation action fields");
            return;
        }

        getServer().getScheduler().runTask(this, () -> {
            if (socket != webSocket || !welcomeReceived || stopping) return;

            ModerationJournal.Entry previous = moderationJournal.get(actionId);
            if (previous == null) {
                if (!moderationJournal.begin(actionId)) {
                    rejectProtocolMessage(webSocket, "moderation journal write failed");
                    return;
                }
            }

            JsonObject acknowledgement = new JsonObject();
            acknowledgement.addProperty("action_id", actionId);
            sendEnvelope(webSocket, "player.moderation.ack", acknowledgement);

            if (previous != null) {
                if ("started".equals(previous.state())) {
                    moderationJournal.complete(actionId, false, "execution_unknown",
                            "Execution outcome is unknown. The action was not replayed.", true);
                    previous = moderationJournal.get(actionId);
                }
                if (previous != null && ("completed".equals(previous.state())
                        || "unknown".equals(previous.state()))) {
                    sendModerationResult(webSocket, actionId,
                            Boolean.TRUE.equals(previous.success()),
                            previous.resultCode() == null ? "execution_unknown" : previous.resultCode(),
                            previous.message() == null ? "Stored moderation result unavailable." : previous.message(),
                            previous.outcomeUnknown());
                }
                return;
            }

            if (!deliveryExpiresAt.isAfter(Instant.now())) {
                String expiredMessage = "Moderation action expired before Paper execution.";
                if (moderationJournal.complete(actionId, false, "delivery_expired",
                        expiredMessage, false)) {
                    sendModerationResult(webSocket, actionId, false, "delivery_expired",
                            expiredMessage, false);
                }
                return;
            }

            boolean success = false;
            boolean outcomeUnknown = false;
            String resultCode = "paper_action_failed";
            String message = "Paper could not complete the moderation action.";
            try {
                PlayerProfile profile = Bukkit.createProfile(playerUuid);
                ProfileBanList profileBans = (ProfileBanList) Bukkit.getBanList(BanList.Type.PROFILE);
                switch (action) {
                    case "kick" -> {
                        Player target = Bukkit.getPlayer(playerUuid);
                        if (target == null || !target.isOnline()) {
                            resultCode = "player_not_online";
                            message = "Player is no longer online.";
                        } else {
                            target.kick(Component.text(reason));
                            success = true;
                            resultCode = "player_kicked";
                            message = "Player was disconnected.";
                        }
                    }
                    case "ban" -> {
                        var existingBan = profileBans.getBanEntry(profile);
                        if (existingBan != null && !MODERATION_BAN_SOURCE.equals(existingBan.getSource())) {
                            resultCode = "player_banned_by_server";
                            message = "An existing ban managed outside ORVEX was left unchanged.";
                        } else {
                            profileBans.addBan(profile, reason, expiresAt, MODERATION_BAN_SOURCE);
                            Player onlineTarget = Bukkit.getPlayer(playerUuid);
                            if (onlineTarget != null && onlineTarget.isOnline()) {
                                onlineTarget.kick(Component.text(reason));
                            }
                            success = true;
                            resultCode = "player_banned";
                            message = expiresAt == null
                                    ? "Player was permanently banned."
                                    : "Player was banned until " + expiresAt + ".";
                        }
                    }
                    case "unban" -> {
                        var existingBan = profileBans.getBanEntry(profile);
                        if (existingBan == null) {
                            resultCode = "player_not_banned";
                            message = "Player does not have an active profile ban.";
                        } else if (!"ORVEX".equals(existingBan.getSource())) {
                            resultCode = "player_ban_not_managed_by_orvex";
                            message = "The existing ban is managed outside ORVEX and was left unchanged.";
                        } else {
                            existingBan.remove();
                            success = true;
                            resultCode = "player_unbanned";
                            message = "ORVEX-managed player ban was removed.";
                        }
                    }
                    default -> throw new IllegalArgumentException("Unsupported moderation action");
                }
            } catch (RuntimeException exception) {
                success = false;
                outcomeUnknown = true;
                resultCode = "paper_execution_uncertain";
                message = "Paper reported an execution error. Verify the server ban list before retrying.";
                getLogger().warning("ORVEX moderation execution failed: " + exception.getClass().getSimpleName());
            }

            if (!moderationJournal.complete(actionId, success, resultCode, message, outcomeUnknown)) {
                getLogger().severe("Moderation result could not be persisted. The action will not be replayed.");
                return;
            }
            sendModerationResult(webSocket, actionId, success, resultCode, message, outcomeUnknown);
        });
    }

    private void sendModerationResult(WebSocket webSocket, String actionId, boolean success,
            String resultCode, String message, boolean outcomeUnknown) {
        JsonObject result = new JsonObject();
        result.addProperty("action_id", actionId);
        result.addProperty("success", success);
        result.addProperty("outcome_unknown", outcomeUnknown);
        result.addProperty("result_code", resultCode);
        result.addProperty("message", message);
        sendEnvelope(webSocket, "player.moderation.result", result);
    }

    private void executeServerCommand(WebSocket webSocket, JsonObject payload) {
        if (!payload.has("command_id") || !payload.has("command")
                || !payload.get("command_id").isJsonPrimitive()
                || !payload.get("command").isJsonPrimitive()) {
            rejectProtocolMessage(webSocket, "invalid command payload");
            return;
        }

        String commandId = payload.get("command_id").getAsString();
        String command = payload.get("command").getAsString();
        try {
            UUID.fromString(commandId);
        } catch (IllegalArgumentException exception) {
            rejectProtocolMessage(webSocket, "invalid command identifier");
            return;
        }
        if (command.isBlank() || command.length() > 256
                || command.chars().anyMatch(Character::isISOControl)) {
            rejectProtocolMessage(webSocket, "invalid command text");
            return;
        }

        getServer().getScheduler().runTask(this, () -> {
            if (socket != webSocket || !welcomeReceived || stopping) return;

            CommandRecord previous;
            synchronized (commandJournal) {
                previous = commandJournal.get(commandId);
                if (previous == null) {
                    commandJournal.put(commandId, new CommandRecord("started", null, null,
                            null, false, System.currentTimeMillis()));
                    if (!persistCommandJournalLocked()) {
                        commandJournal.remove(commandId);
                        rejectProtocolMessage(webSocket, "command journal write failed");
                        return;
                    }
                }
            }

            JsonObject acknowledgement = new JsonObject();
            acknowledgement.addProperty("command_id", commandId);
            sendEnvelope(webSocket, "command.ack", acknowledgement);

            if (previous != null) {
                CommandRecord replay = previous;
                if ("started".equals(replay.state)) {
                    replay = new CommandRecord("unknown", false,
                            "Execution outcome unknown. Command was not replayed.",
                            replay.output, replay.outputTruncated, System.currentTimeMillis());
                    synchronized (commandJournal) {
                        commandJournal.put(commandId, replay);
                        if (!persistCommandJournalLocked()) {
                            rejectProtocolMessage(webSocket, "command journal write failed");
                            return;
                        }
                    }
                }
                if ("completed".equals(replay.state) || "unknown".equals(replay.state)) {
                    sendCommandResult(webSocket, commandId, Boolean.TRUE.equals(replay.success),
                            replay.message == null ? "Previous command result unavailable." : replay.message,
                            replay.output, replay.outputTruncated, "unknown".equals(replay.state));
                }
                return;
            }

            boolean accepted;
            String message;
            CommandOutput output = new CommandOutput();
            ConsoleCommandSender capturingSender = capturingConsoleSender(output);
            activeCommandOutput.set(output);
            try {
                accepted = Bukkit.dispatchCommand(capturingSender, command);
                message = accepted ? "Command dispatched by Paper." : "Paper did not find or accept the command.";
            } catch (RuntimeException exception) {
                accepted = false;
                message = "Paper failed to dispatch the command.";
                getLogger().warning("ORVEX command dispatch failed: " + exception.getClass().getSimpleName());
            } finally {
                activeCommandOutput.remove();
            }

            if ("plugins".equalsIgnoreCase(command)) {
                getLogger().info("ORVEX command output diagnostics: sendMessageCalls="
                        + output.sendMessageCalls() + ", capturedChars=" + output.value().length()
                        + ", truncated=" + output.truncated());
            }
            CommandRecord completed = new CommandRecord("completed", accepted, message,
                    output.value(), output.truncated(), System.currentTimeMillis());
            synchronized (commandJournal) {
                commandJournal.put(commandId, completed);
                if (!persistCommandJournalLocked()) {
                    // The durable 'started' marker remains. Never execute this ID again.
                    commandJournal.put(commandId, new CommandRecord("unknown", false,
                            "Execution outcome unknown because the result could not be persisted.",
                            output.value(), output.truncated(), System.currentTimeMillis()));
                    persistCommandJournalLocked();
                    return;
                }
            }
            sendCommandResult(webSocket, commandId, accepted, message,
                    output.value(), output.truncated(), false);
        });
    }

    private void sendCommandResult(WebSocket webSocket, String commandId, boolean success, String message,
            String output, boolean outputTruncated, boolean outcomeUnknown) {
        JsonObject result = new JsonObject();
        result.addProperty("command_id", commandId);
        result.addProperty("success", success);
        result.addProperty("message", message);
        if (output == null || output.isEmpty()) result.add("output", null);
        else result.addProperty("output", output);
        result.addProperty("output_truncated", outputTruncated);
        result.addProperty("outcome_unknown", outcomeUnknown);
        sendEnvelope(webSocket, "command.result", result);
    }

    private ConsoleCommandSender capturingConsoleSender(CommandOutput output) {
        ConsoleCommandSender delegate = Bukkit.getConsoleSender();
        return (ConsoleCommandSender) Proxy.newProxyInstance(
                ConsoleCommandSender.class.getClassLoader(),
                new Class<?>[] {ConsoleCommandSender.class},
                (proxy, method, arguments) -> {
                    if ("sendMessage".equals(method.getName())) {
                        output.recordSendMessageCall();
                    }
                    if ("sendMessage".equals(method.getName()) && arguments != null) {
                        for (Object argument : arguments) {
                            if (argument instanceof String message) {
                                output.append(message);
                            } else if (argument instanceof String[] messages) {
                                for (String message : messages) output.append(message);
                            } else if (argument instanceof Component component) {
                                output.append(PlainTextComponentSerializer.plainText().serialize(component));
                            } else if (argument instanceof ComponentLike componentLike) {
                                output.append(PlainTextComponentSerializer.plainText().serialize(componentLike.asComponent()));
                            } else if (argument instanceof Component[] components) {
                                for (Component component : components) {
                                    output.append(PlainTextComponentSerializer.plainText().serialize(component));
                                }
                            }
                        }
                    }
                    try {
                        return method.invoke(delegate, arguments);
                    } catch (InvocationTargetException exception) {
                        throw exception.getCause();
                    }
                });
    }

    private record CommandRecord(String state, Boolean success, String message,
            String output, boolean outputTruncated, long updatedAt) {
    }

    private static final class CommandOutput {
        private static final int MAX_BYTES = 8192;
        private static final int MAX_LINES = 100;
        private final StringBuilder value = new StringBuilder();
        private int bytes;
        private int lines = 1;
        private boolean truncated;
        private int sendMessageCalls;

        synchronized void recordSendMessageCall() {
            sendMessageCalls++;
        }

        synchronized int sendMessageCalls() {
            return sendMessageCalls;
        }

        synchronized boolean hasSenderOutput() {
            return sendMessageCalls > 0;
        }

        synchronized void append(String message) {
            if (message == null || message.isEmpty()) return;
            for (int offset = 0; offset < message.length();) {
                int codePoint = message.codePointAt(offset);
                offset += Character.charCount(codePoint);
                if (codePoint == '\r') continue;
                if (Character.isISOControl(codePoint) && codePoint != '\n' && codePoint != '\t') continue;
                if (codePoint == '\n' && lines >= MAX_LINES) {
                    truncated = true;
                    return;
                }
                int size = new String(Character.toChars(codePoint)).getBytes(StandardCharsets.UTF_8).length;
                if (bytes + size > MAX_BYTES) {
                    truncated = true;
                    return;
                }
                value.appendCodePoint(codePoint);
                bytes += size;
                if (codePoint == '\n') lines++;
            }
            if (value.length() > 0 && value.charAt(value.length() - 1) != '\n') {
                if (bytes < MAX_BYTES && lines < MAX_LINES) {
                    value.append('\n');
                    bytes++;
                } else {
                    truncated = true;
                }
            }
        }

        synchronized String value() {
            return value.toString().stripTrailing();
        }

        synchronized boolean truncated() {
            return truncated;
        }
    }

    private void rejectProtocolMessage(WebSocket webSocket, String reason) {
        getLogger().warning("ORVEX protocol message rejected: " + reason + ".");
        webSocket.sendClose(1002, reason);
    }

    private void installLogCapture() {
        serverLogContext = (LoggerContext) LogManager.getContext(false);
        serverLogAppender = new AbstractAppender(
                "ORVEX-ServerLogCapture", null, null, true, Property.EMPTY_ARRAY) {
            @Override
            public void append(LogEvent event) {
                if (event == null || event.getMessage() == null) {
                    return;
                }
                org.apache.logging.log4j.Level eventLevel = event.getLevel();
                if (eventLevel == null || eventLevel.intLevel() > org.apache.logging.log4j.Level.INFO.intLevel()) {
                    return;
                }
                String eventLogger = event.getLoggerName();
                CommandOutput commandOutput = activeCommandOutput.get();
                if (commandOutput != null && !commandOutput.hasSenderOutput()
                        && (eventLogger == null || !eventLogger.startsWith("dev.orvex.paper"))) {
                    commandOutput.append(event.getMessage().getFormattedMessage());
                }
                String level = eventLevel.intLevel() <= org.apache.logging.log4j.Level.ERROR.intLevel()
                        ? "ERROR"
                        : eventLevel.intLevel() <= org.apache.logging.log4j.Level.WARN.intLevel()
                            ? "WARN"
                            : "INFO";
                captureServerLog(
                        event.getLoggerName(),
                        event.getTimeMillis(),
                        level,
                        event.getMessage().getFormattedMessage()
                );
            }
        };
        serverLogAppender.start();
        var configuration = serverLogContext.getConfiguration();
        configuration.addAppender(serverLogAppender);
        configuration.getRootLogger().addAppender(serverLogAppender, org.apache.logging.log4j.Level.INFO, null);
        serverLogContext.updateLoggers();
    }

    private void captureServerLog(String loggerName, long occurredAtMillis, String level, String rawMessage) {
        String logger = loggerName == null ? "MinecraftServer" : loggerName;
        String normalizedLogger = logger.toLowerCase(java.util.Locale.ROOT);
        if (normalizedLogger.contains("chat") || normalizedLogger.startsWith("dev.orvex.paper")) {
            return;
        }

        String message = rawMessage;
        if (message == null || message.isBlank() || CHAT_LINE.matcher(message).matches()
                || message.contains("[Not Secure]")) {
            return;
        }

        message = SECRET.matcher(message).replaceAll("$1$2[REDACTED]");
        message = IPV4.matcher(message).replaceAll("[IP REDACTED]");
        message = sanitizeLogText(message, 512);
        logger = sanitizeLogText(logger, 128);
        if (message.isBlank() || logger.isBlank()) {
            return;
        }

        ServerLogEntry entry = new ServerLogEntry(
                UUID.randomUUID().toString(),
                occurredAtMillis,
                level,
                logger,
                message
        );
        synchronized (logQueueLock) {
            while (logQueue.size() >= MAX_LOG_QUEUE) {
                logQueue.removeFirst();
            }
            logQueue.addLast(entry);
        }
    }

    private static String sanitizeLogText(String value, int maxLength) {
        StringBuilder sanitized = new StringBuilder(Math.min(value.length(), maxLength));
        for (int index = 0; index < value.length() && sanitized.length() < maxLength; index++) {
            char character = value.charAt(index);
            if (!Character.isISOControl(character) || character == '\n' || character == '\r' || character == '\t') {
                sanitized.append(character);
            }
        }
        return sanitized.toString();
    }

    private void sendPendingLogs() {
        WebSocket current = socket;
        if (current == null || stopping || !welcomeReceived) {
            return;
        }

        JsonObject batch;
        synchronized (logQueueLock) {
            long now = System.currentTimeMillis();
            if (pendingLogBatch == null) {
                if (logQueue.isEmpty()) {
                    return;
                }
                String batchId = UUID.randomUUID().toString();
                JsonArray entries = new JsonArray();
                List<String> eventIds = new ArrayList<>();
                int count = 0;
                for (ServerLogEntry entry : logQueue) {
                    if (count++ >= MAX_LOG_BATCH) {
                        break;
                    }
                    JsonObject item = new JsonObject();
                    item.addProperty("event_id", entry.eventId());
                    item.addProperty("occurred_at_ms", entry.occurredAtMillis());
                    item.addProperty("level", entry.level());
                    item.addProperty("logger", entry.logger());
                    item.addProperty("message", entry.message());
                    entries.add(item);
                    eventIds.add(entry.eventId());
                }
                pendingLogBatch = new JsonObject();
                pendingLogBatch.addProperty("batch_id", batchId);
                pendingLogBatch.add("entries", entries);
                pendingLogEventIds = List.copyOf(eventIds);
            } else if (now - lastLogBatchSentAt < 5_000L) {
                return;
            }
            batch = pendingLogBatch.deepCopy();
            lastLogBatchSentAt = now;
        }
        sendEnvelope(current, "server.logs", batch);
    }

    private record ServerLogEntry(
            String eventId,
            long occurredAtMillis,
            String level,
            String logger,
            String message
    ) { }

    @EventHandler
    public void onPlayerJoin(PlayerJoinEvent event) {
        schedulePlayerSnapshot();
    }

    @EventHandler
    public void onPlayerQuit(PlayerQuitEvent event) {
        schedulePlayerSnapshot();
    }

    private void schedulePlayerSnapshot() {
        if (stopping || !welcomeReceived) {
            return;
        }
        if (playerSnapshotTask != null) {
            return;
        }
        playerSnapshotTask = getServer().getScheduler().runTaskLater(this, () -> {
            playerSnapshotTask = null;
            sendPlayerSnapshot();
        }, 1L);
    }

    private void sendPlayerSnapshot() {
        WebSocket current = socket;
        if (current == null || stopping || !welcomeReceived) {
            return;
        }

        var onlinePlayers = Bukkit.getOnlinePlayers();
        if (onlinePlayers.size() > MAX_PLAYER_SNAPSHOT_SIZE) {
            getLogger().warning("Player snapshot skipped because the online player count exceeds the protocol limit.");
            return;
        }

        JsonArray players = new JsonArray();
        for (Player player : onlinePlayers) {
            JsonObject item = new JsonObject();
            item.addProperty("uuid", player.getUniqueId().toString());
            item.addProperty("username", player.getName());
            players.add(item);
        }

        JsonObject snapshot = new JsonObject();
        snapshot.addProperty("snapshot_id", UUID.randomUUID().toString());
        snapshot.addProperty("observed_at_ms", System.currentTimeMillis());
        snapshot.add("players", players);
        sendEnvelope(current, "players.snapshot", snapshot);
    }

    private void sendHeartbeatAndStatus() {
        WebSocket current = socket;
        if (current == null || stopping || !welcomeReceived) {
            return;
        }

        sendEnvelope(current, "heartbeat", new JsonObject());

        Runtime runtime = Runtime.getRuntime();
        JsonObject status = new JsonObject();
        status.addProperty("online_players", Bukkit.getOnlinePlayers().size());
        status.addProperty("max_players", Bukkit.getMaxPlayers());
        double[] recentTps = Bukkit.getTPS();
        if (recentTps.length > 0 && Double.isFinite(recentTps[0])) {
            status.addProperty("tps", Math.max(0.0, Math.min(20.0, recentTps[0])));
        }
        double averageMspt = Bukkit.getAverageTickTime();
        if (Double.isFinite(averageMspt) && averageMspt >= 0.0) {
            status.addProperty("mspt", averageMspt);
        }
        status.addProperty("memory_used_bytes", runtime.totalMemory() - runtime.freeMemory());
        status.addProperty("memory_max_bytes", runtime.maxMemory());
        status.addProperty("uptime_seconds",
                java.lang.management.ManagementFactory.getRuntimeMXBean().getUptime() / 1000L);
        sendEnvelope(current, "server.status", status);
        sendPlayerSnapshot();
    }

    private void sendEnvelope(WebSocket webSocket, String type, JsonObject payload) {
        JsonObject envelope = new JsonObject();
        envelope.addProperty("protocol_version", PROTOCOL_VERSION);
        envelope.addProperty("message_id", UUID.randomUUID().toString());
        envelope.addProperty("message_type", type);
        envelope.add("payload", payload);
        webSocket.sendText(gson.toJson(envelope), true)
                .whenComplete((ignored, error) -> {
                    if (error != null && socket == webSocket && !stopping) {
                        getLogger().warning("ORVEX message delivery failed. Reconnecting.");
                        scheduleReconnect();
                    }
                });
    }

    private void scheduleReconnect() {
        if (stopping || !reconnectScheduled.compareAndSet(false, true)) {
            return;
        }
        stopHeartbeat();
        getServer().getScheduler().runTask(this, () -> {
            long baseDelay = Math.min(5L << Math.min(reconnectAttempts, 6), 300L);
            long jitter = ThreadLocalRandom.current().nextLong(0, 6);
            reconnectAttempts++;
            getServer().getScheduler().runTaskLater(this, () -> {
                reconnectScheduled.set(false);
                connect();
            }, (baseDelay + jitter) * 20L);
        });
    }

    private void restrictConfigFile() {
        try {
            Set<PosixFilePermission> permissions = EnumSet.of(
                    PosixFilePermission.OWNER_READ,
                    PosixFilePermission.OWNER_WRITE
            );
            Files.setPosixFilePermissions(getDataFolder().toPath().resolve("config.yml"), permissions);
        } catch (IOException | UnsupportedOperationException exception) {
            getLogger().warning("Could not restrict config.yml permissions on this filesystem. Protect the server directory.");
        }
    }

    @Override
    public void onDisable() {
        stopping = true;
        stopHeartbeat();
        WebSocket current = socket;
        socket = null;
        if (current != null) {
            current.sendClose(WebSocket.NORMAL_CLOSURE, "plugin disabled");
        }
        if (serverLogAppender != null && serverLogContext != null) {
            var configuration = serverLogContext.getConfiguration();
            configuration.getRootLogger().removeAppender(serverLogAppender.getName());
            configuration.getAppenders().remove(serverLogAppender.getName());
            serverLogAppender.stop();
            serverLogContext.updateLoggers();
            serverLogAppender = null;
            serverLogContext = null;
        }
    }

    private final class AgentListener implements WebSocket.Listener {
        @Override
        public void onOpen(WebSocket webSocket) {
            socket = webSocket;
            reconnectScheduled.set(false);
            getLogger().info("Connected to ORVEX Agent Gateway. Waiting for protocol handshake.");
            sendHello(webSocket);
            webSocket.request(1);
        }

        @Override
        public CompletionStage<?> onText(WebSocket webSocket, CharSequence data, boolean last) {
            try {
                if (socket != webSocket) {
                    return CompletableFuture.completedFuture(null);
                }
                fragments.append(data);
                if (fragments.length() > 64 * 1024) {
                    rejectProtocolMessage(webSocket, "server message exceeds size limit");
                    fragments.setLength(0);
                } else if (last) {
                    handleServerMessage(webSocket, fragments.toString());
                    fragments.setLength(0);
                }
            } finally {
                webSocket.request(1);
            }
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletionStage<?> onClose(WebSocket webSocket, int statusCode, String reason) {
            boolean currentConnection = socket == webSocket;
            if (currentConnection) {
                socket = null;
                stopHeartbeat();
            }
            if (currentConnection && !stopping) {
                getLogger().warning("ORVEX connection closed. Reconnecting.");
                scheduleReconnect();
            }
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public void onError(WebSocket webSocket, Throwable error) {
            boolean currentConnection = socket == webSocket;
            if (currentConnection) {
                socket = null;
                stopHeartbeat();
            }
            if (currentConnection && !stopping) {
                getLogger().warning("ORVEX connection error: " + error.getClass().getSimpleName());
                scheduleReconnect();
            }
        }

        private final StringBuilder fragments = new StringBuilder();
    }

    private static final class CompletableFutureRunner {
        private CompletableFutureRunner() {
        }

        private static void run(JavaPlugin plugin, Runnable action) {
            java.util.concurrent.CompletableFuture.runAsync(action)
                    .exceptionally(error -> {
                        plugin.getLogger().severe("ORVEX background initialization failed: "
                                + error.getClass().getSimpleName());
                        return null;
                    });
        }
    }
}
