package org.baremetal.llm;

import android.content.Context;
import android.os.Bundle;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;
import org.baremetal.llm.data.ExportVerification;
import org.baremetal.llm.data.SettingsValidationKt;
import org.baremetal.llm.engine.JniNativeEngine;
import org.baremetal.llm.engine.LoadOutcome;
import org.baremetal.llm.engine.NativeBridge;
import org.baremetal.llm.engine.NativeEngine;
import org.baremetal.llm.engine.SessionConfig;
import org.baremetal.llm.engine.SessionInfo;
import org.baremetal.llm.engine.SessionManager;
import org.baremetal.llm.engine.SessionParams;
import org.baremetal.llm.model.AppSettings;
import org.junit.Assume;
import org.junit.Test;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

/**
 * Emulator instrumentation regressions for the Phase 14 Android work:
 * long generations (>512 JNI token callbacks, H-A7 local reference frame),
 * shared telemetry JSON from nativeMetrics, settings validation and export
 * read-back verification. Runs in the target app process.
 */
public class AndroidRegressionTest {
    private static final String TAG = "BMLLM_TEST";

    /** Injected by BenchInstrumentation before each test run. */
    public static Context targetContext;
    public static Bundle instrumentationArgs = new Bundle();

    private Context targetContext() {
        if (targetContext == null) {
            throw new IllegalStateException("targetContext was not injected by instrumentation");
        }
        return targetContext;
    }

    private static File findOptionalBaseModel(Context ctx) {
        Bundle args = instrumentationArgs;
        String arg = args.getString("model");
        if (arg != null && !arg.isEmpty()) {
            File f = new File(arg);
            if (f.canRead()) return f;
        }
        File models = new File(ctx.getFilesDir(), "models");
        String[] preferred = {
            "stories260K-f32.gguf",
            "stories260K-q4_0.gguf",
            "stories260K-f16.gguf",
            "stories260K-q8_0.gguf",
            "smollm2-135m-q4_0.gguf",
        };
        for (String name : preferred) {
            File f = new File(models, name);
            if (f.canRead()) return f;
        }
        File[] files = models.listFiles((dir, name) -> name.endsWith(".gguf"));
        if (files != null && files.length > 0) {
            return files[0];
        }
        return null;
    }

    private static File findBaseModel(Context ctx) {
        File model = findOptionalBaseModel(ctx);
        if (model == null) {
            fail("no GGUF model found; pass -e model /data/local/tmp/<model>.gguf or import one into filesDir/models");
        }
        return model;
    }

    private static final String LIFE_CYCLE_SKIP =
        "no GGUF model file on device; pass -e model /data/local/tmp/<model>.gguf or import one into filesDir/models";

    private static File requireLifecycleModel(Context ctx) {
        File model = findOptionalBaseModel(ctx);
        Assume.assumeTrue(LIFE_CYCLE_SKIP, model != null);
        return model;
    }

    private static List<String> supportedBackends() {
        List<String> out = new ArrayList<>();
        try {
            JSONObject caps = new JSONObject(NativeBridge.nativeBackendCapabilities());
            JSONArray arr = caps.optJSONArray("backends");
            if (arr != null) {
                for (int i = 0; i < arr.length(); i++) {
                    String name = arr.optString(i, "");
                    if (!name.isEmpty() && !out.contains(name)) out.add(name);
                }
            }
        } catch (Throwable ignored) {
            // Old library: fall back to the legacy list.
        }
        if (out.isEmpty()) {
            out.add("aarch64");
            out.add("scalar");
        }
        return out;
    }

    private static kotlin.jvm.functions.Function1<String, SessionParams> lifecycleParams(final String backend) {
        return new kotlin.jvm.functions.Function1<String, SessionParams>() {
            @Override
            public SessionParams invoke(String infoJson) {
                int maxSeq = 128;
                try {
                    JSONObject info = new JSONObject(infoJson);
                    JSONObject cfg = info.optJSONObject("config");
                    if (cfg != null) maxSeq = cfg.optInt("max_seq_len", 128);
                } catch (Throwable ignored) {
                }
                int ctx = Math.max(16, Math.min(128, Math.max(16, maxSeq)));
                return new SessionParams(ctx, 2, backend);
            }
        };
    }

    private static kotlin.jvm.functions.Function0<Boolean> notCancelled() {
        return new kotlin.jvm.functions.Function0<Boolean>() {
            @Override
            public Boolean invoke() {
                return false;
            }
        };
    }

    private static NativeEngine.TokenCallback noopTokenCallback() {
        return new NativeEngine.TokenCallback() {
            @Override
            public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                long prefillNs, int decodeTokens, long decodeNs, int position) {
            }

            @Override
            public void onTokenPart(int tokenId, String piece, int kind, long ttftNs, int prefillTokens,
                                    long prefillNs, int decodeTokens, long decodeNs, int position) {
            }
        };
    }

    private static SessionInfo loadLifecycleSession(SessionManager manager, File model, String backend)
        throws Exception {
        LoadOutcome outcome = manager.loadModel(
            model.getAbsolutePath(),
            model.getName(),
            backend,
            lifecycleParams(backend),
            notCancelled()
        );
        assertTrue("expected loaded model, got " + outcome, outcome instanceof LoadOutcome.Loaded);
        return ((LoadOutcome.Loaded) outcome).getInfo();
    }

    private static JSONObject generateShort(SessionManager manager, File model, String backend) throws Exception {
        String name = model.getName();
        SessionConfig cfg = manager.snapshot().getSessionConfig();
        int ctxLen = cfg != null ? cfg.getContextLen() : 128;
        int workers = cfg != null ? cfg.getWorkers() : 2;
        SessionParams params = new SessionParams(ctxLen, workers, backend);
        int maxTokens = Math.min(8, Math.max(1, ctxLen / 4));
        return new JSONObject(manager.generate(
            model.getAbsolutePath(),
            name,
            params,
            false,
            false,
            "hi",
            maxTokens,
            0.0f,
            0,
            1.0f,
            0L,
            false,
            noopTokenCallback(),
            null
        ).getStatsJson());
    }

    /**
     * Opt-in timing of the app's own chat path (`SessionManager.generate`):
     * a ~500-token prompt, 16 greedy tokens, fresh session per run. Skipped
     * unless `-e timing 1`; needs `-e model <path>`. Logs one JSON line per
     * run under tag `bmllm-timing` (prefill/decode tokens, ns, tok/s, text).
     */
    @Test
    public void chatPrefillTiming() throws Exception {
        Assume.assumeTrue("timing run only with -e timing 1",
            "1".equals(instrumentationArgs.getString("timing")));
        File model = findBaseModel(targetContext());
        int runs = Integer.parseInt(instrumentationArgs.getString("timing_runs", "3"));
        StringBuilder sb = new StringBuilder();
        long handle = NativeBridge.nativeOpenModel(model.getAbsolutePath());
        try {
            while (NativeBridge.nativeTokenize(handle, sb.toString(), false).length < 500) {
                sb.append("The keeper of the little lighthouse wrote down the weather, the ships ")
                  .append("that passed and the birds that rested on the rail each evening. ");
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
        String prompt = sb.toString() + "Summarise the keeper's notes.";
        for (int r = 0; r < runs; r++) {
            SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
            try {
                final SessionParams params = new SessionParams(2048, 4, "aarch64");
                LoadOutcome outcome = manager.loadModel(model.getAbsolutePath(), model.getName(),
                    "aarch64", new kotlin.jvm.functions.Function1<String, SessionParams>() {
                        @Override
                        public SessionParams invoke(String ignored) {
                            return params;
                        }
                    }, notCancelled());
                assertTrue("expected loaded model, got " + outcome, outcome instanceof LoadOutcome.Loaded);
                final List<Integer> ids = new ArrayList<>();
                NativeEngine.TokenCallback collect = new NativeEngine.TokenCallback() {
                    @Override
                    public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                        long prefillNs, int decodeTokens, long decodeNs, int position) {
                        ids.add(tokenId);
                    }

                    @Override
                    public void onTokenPart(int tokenId, String piece, int kind, long ttftNs,
                                            int prefillTokens, long prefillNs, int decodeTokens,
                                            long decodeNs, int position) {
                        ids.add(tokenId);
                    }
                };
                JSONObject stats = new JSONObject(manager.generate(model.getAbsolutePath(),
                    model.getName(), params, false, false, prompt, 16, 0.0f, 0, 1.0f, 0L, false,
                    collect, null).getStatsJson());
                assertTrue("prefill must run tokens", stats.getInt("prefill_tokens") >= 500);
                stats.put("token_ids", new JSONArray(ids));
                Log.i("bmllm-timing", "run " + r + " " + stats);
            } finally {
                manager.destroy();
            }
            Thread.sleep(3000);
        }
    }

    @Test
    public void lifecycleLoadPrefillGenerate() throws Exception {
        Context ctx = targetContext();
        File model = requireLifecycleModel(ctx);
        String backend = supportedBackends().get(0);
        SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        try {
            SessionInfo loaded = loadLifecycleSession(manager, model, backend);
            JSONObject stats = generateShort(manager, model, backend);
            assertTrue("prefill must run tokens", stats.getInt("prefill_tokens") > 0);
            assertTrue("generation must produce tokens", stats.getInt("generated") > 0);
            assertFalse("uncancelled run must not report cancelled", stats.optBoolean("cancelled", true));
            assertTrue(manager.snapshot().getSessionReady());
            assertEquals(loaded.getRuntimeBackend(), manager.snapshot().getRuntimeBackend());
        } finally {
            manager.destroy();
        }
    }

    @Test
    public void lifecycleCancelEndsGenerationBeforeNextTurn() throws Exception {
        Context ctx = targetContext();
        File base = requireLifecycleModel(ctx);
        File model = ensureExtendedModel(ctx, base);
        boolean deleteAfter = !model.equals(base);
        final String backend = supportedBackends().get(0);
        SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        try {
            LoadOutcome outcome = manager.loadModel(
                model.getAbsolutePath(),
                model.getName(),
                backend,
                new kotlin.jvm.functions.Function1<String, SessionParams>() {
                    @Override
                    public SessionParams invoke(String infoJson) {
                        return new SessionParams(1024, 4, backend);
                    }
                },
                notCancelled()
            );
            assertTrue(outcome instanceof LoadOutcome.Loaded);
            final CountDownLatch firstToken = new CountDownLatch(1);
            final AtomicReference<Throwable> failure = new AtomicReference<>();
            final AtomicReference<JSONObject> cancelledStats = new AtomicReference<>();
            Thread generator = new Thread(() -> {
                try {
                    String statsJson = manager.generate(
                        model.getAbsolutePath(),
                        model.getName(),
                        new SessionParams(1024, 4, backend),
                        false,
                        false,
                        "Once upon a time there was a small lighthouse on a windy island.",
                        800,
                        0.0f,
                        0,
                        1.0f,
                        0L,
                        false,
                        new NativeEngine.TokenCallback() {
                            @Override
                            public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                                long prefillNs, int decodeTokens, long decodeNs, int position) {
                                firstToken.countDown();
                            }

                            @Override
                            public void onTokenPart(int tokenId, String piece, int kind, long ttftNs,
                                                    int prefillTokens, long prefillNs, int decodeTokens,
                                                    long decodeNs, int position) {
                            }
                        },
                        null
                    ).getStatsJson();
                    cancelledStats.set(new JSONObject(statsJson));
                } catch (Throwable t) {
                    failure.set(t);
                }
            }, "bmllm-lifecycle-cancel");
            generator.start();
            assertTrue("expected first token before cancel", firstToken.await(10, TimeUnit.SECONDS));
            manager.cancel();
            generator.join(10000);
            assertNull(failure.get());
            assertNotNull(cancelledStats.get());
            assertTrue("cancelled generation must report cancelled",
                cancelledStats.get().optBoolean("cancelled", false));
            assertTrue("cancel must end before 800 tokens",
                cancelledStats.get().getInt("generated") < 800);
            JSONObject next = generateShort(manager, model, backend);
            assertFalse(next.optBoolean("cancelled", true));
            assertTrue(next.getInt("generated") > 0);
        } finally {
            manager.destroy();
            if (deleteAfter && model.exists()) {
                //noinspection ResultOfMethodCallIgnored
                model.delete();
            }
        }
    }

    @Test
    public void lifecycleRepeatedSessions() throws Exception {
        Context ctx = targetContext();
        File model = requireLifecycleModel(ctx);
        String backend = supportedBackends().get(0);
        for (int i = 0; i < 3; i++) {
            SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
            try {
                loadLifecycleSession(manager, model, backend);
                JSONObject stats = generateShort(manager, model, backend);
                assertTrue(stats.getInt("generated") > 0);
            } finally {
                manager.destroy();
            }
        }
    }

    @Test
    public void lifecycleBackendSwitchSupported() throws Exception {
        Context ctx = targetContext();
        File model = requireLifecycleModel(ctx);
        List<String> supported = supportedBackends();
        String initial = supported.get(0);
        String next = null;
        for (String candidate : supported) {
            if (!candidate.equals(initial)) {
                next = candidate;
                break;
            }
        }
        Assume.assumeTrue("only one supported backend on this library; cannot switch", next != null);
        SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        try {
            SessionInfo loaded = loadLifecycleSession(manager, model, initial);
            SessionConfig cfg = loaded.getConfig();
            SessionInfo switched = manager.rebuildSession(
                model.getAbsolutePath(), model.getName(), cfg.getContextLen(), cfg.getWorkers(), next
            );
            assertEquals(next, switched.getConfig().getBackend());
            JSONObject stats = new JSONObject(switched.getStatsJson());
            JSONObject provenance = stats.optJSONObject("execution_provenance");
            assertNotNull("backend switch stats must carry provenance", provenance);
            assertEquals(next, provenance.optString("requested_backend"));
            assertEquals(switched.getRuntimeBackend(), provenance.optString("effective_backend"));
            assertEquals(switched.getRuntimeBackend(), stats.optString("backend"));
            assertEquals(switched.getRuntimeBackend(), manager.snapshot().getRuntimeBackend());
            JSONObject generated = generateShort(manager, model, next);
            JSONObject genProv = generated.optJSONObject("execution_provenance");
            assertNotNull(genProv);
            assertEquals(next, genProv.optString("requested_backend"));
            assertEquals(switched.getRuntimeBackend(), genProv.optString("effective_backend"));
        } finally {
            manager.destroy();
        }
    }

    @Test
    public void lifecycleUnsupportedBackendRefusedWithReason() throws Exception {
        Context ctx = targetContext();
        File model = requireLifecycleModel(ctx);
        List<String> supported = supportedBackends();
        String initial = supported.get(0);
        String unsupported = supported.contains("ounpu") ? "neon" : "ounpu";
        SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        try {
            SessionInfo loaded = loadLifecycleSession(manager, model, initial);
            SessionConfig cfg = loaded.getConfig();
            Throwable refusal = null;
            try {
                manager.rebuildSession(
                    model.getAbsolutePath(), model.getName(), cfg.getContextLen(), cfg.getWorkers(), unsupported
                );
            } catch (Throwable t) {
                refusal = t;
            }
            assertNotNull("unsupported backend must be refused", refusal);
            String message = String.valueOf(refusal.getMessage()).toLowerCase();
            boolean hasReason = message.contains("unknown backend")
                || message.contains("no accelerator factory")
                || message.contains("plain q8_0")
                || message.contains("accelerator");
            assertTrue("refusal must carry its reason, got: " + refusal.getMessage(), hasReason);
            assertEquals("failed switch must retain the old session",
                loaded.getRuntimeBackend(), manager.snapshot().getRuntimeBackend());
            assertTrue(manager.snapshot().getSessionReady());
            JSONObject after = generateShort(manager, model, initial);
            assertTrue(after.getInt("generated") > 0);
        } finally {
            manager.destroy();
        }
    }

    @Test
    public void lifecycleProvenanceNamesRealBackend() throws Exception {
        Context ctx = targetContext();
        File model = requireLifecycleModel(ctx);
        String backend = supportedBackends().get(0);
        SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        try {
            loadLifecycleSession(manager, model, backend);
            JSONObject stats = generateShort(manager, model, backend);
            JSONObject provenance = stats.optJSONObject("execution_provenance");
            assertNotNull("stats must carry execution provenance", provenance);
            String effective = stats.optString("backend");
            assertEquals(backend, provenance.optString("requested_backend"));
            assertEquals(effective, provenance.optString("effective_backend"));
            assertEquals(effective, manager.snapshot().getRuntimeBackend());
            JSONObject metrics = new JSONObject(manager.metrics());
            JSONObject metricsProv = metrics.optJSONObject("execution_provenance");
            assertNotNull("metrics must carry execution provenance", metricsProv);
            assertEquals(backend, metricsProv.optString("requested_backend"));
            assertEquals(effective, metricsProv.optString("effective_backend"));
            assertEquals(effective, metrics.optString("backend"));
        } finally {
            manager.destroy();
        }
    }

    /** Every backend the library offers must generate and name itself. */
    @Test
    public void lifecycleEveryBackendGenerates() throws Exception {
        File model = requireLifecycleModel(targetContext());
        for (String backend : supportedBackends()) {
            SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
            try {
                loadLifecycleSession(manager, model, backend);
                JSONObject stats = generateShort(manager, model, backend);
                assertTrue(backend, stats.getInt("generated") > 0);
                JSONObject provenance = stats.getJSONObject("execution_provenance");
                assertEquals(backend, provenance.optString("requested_backend"));
                assertEquals(stats.optString("backend"), provenance.optString("effective_backend"));
                Log.i(TAG, "PROVENANCE " + backend + " " + provenance);
            } finally {
                manager.destroy();
            }
        }
    }

    /** Switches between two models in one manager; pass -e model2 PATH. */
    @Test
    public void lifecycleModelSwitch() throws Exception {
        File first = requireLifecycleModel(targetContext());
        String other = instrumentationArgs.getString("model2");
        Assume.assumeTrue("no second model: pass -e model2 PATH",
            other != null && new File(other).canRead());
        File second = new File(other);
        String backend = supportedBackends().get(0);
        SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        try {
            for (File model : new File[] {first, second, first}) {
                loadLifecycleSession(manager, model, backend);
                assertEquals(model.getName(), manager.snapshot().getLoadedModelName());
                assertTrue(generateShort(manager, model, backend).getInt("generated") > 0);
            }
        } finally {
            manager.destroy();
        }
    }

    /** A Stop sent while the prompt is still being read must end the turn. */
    @Test
    public void lifecycleStopDuringPrefill() throws Exception {
        final File model = requireLifecycleModel(targetContext());
        final String backend = supportedBackends().get(0);
        final SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
        StringBuilder prompt = new StringBuilder();
        for (int i = 0; i < 60; i++) prompt.append("a ");
        final String text = prompt.toString();
        try {
            SessionInfo info = loadLifecycleSession(manager, model, backend);
            final SessionParams params = new SessionParams(
                info.getConfig().getContextLen(), info.getConfig().getWorkers(), backend);
            int cancelled = 0;
            for (int round = 0; round < 20; round++) {
                final AtomicReference<Object> result = new AtomicReference<>();
                manager.armGeneration();
                Thread worker = new Thread(() -> {
                    try {
                        result.set(new JSONObject(manager.generate(model.getAbsolutePath(), model.getName(),
                            params, false, false, text, 32, 0.0f, 0, 1.0f, 0L, false,
                            noopTokenCallback(), null).getStatsJson()));
                    } catch (Throwable t) {
                        result.set(t);
                    }
                });
                worker.start();
                Thread.sleep(0, 200_000 * (round % 5));
                manager.cancel();
                worker.join(10000);
                assertFalse("turn still running 10 s after Stop", worker.isAlive());
                Object r = result.get();
                if (r instanceof JSONObject) {
                    if (((JSONObject) r).optBoolean("cancelled")) cancelled++;
                } else {
                    assertTrue(String.valueOf(r), r instanceof org.baremetal.llm.engine.GenerationCancelledException);
                    cancelled++;
                }
                manager.reset();
            }
            Log.i(TAG, "STOP cancelled " + cancelled + " of 20");
            assertTrue("no Stop took effect", cancelled > 0);
            assertFalse(generateShort(manager, model, backend).optBoolean("cancelled", true));
        } finally {
            manager.destroy();
        }
    }

    private static long residentKib() throws Exception {
        for (String line : readText(new File("/proc/self/status")).split("\n")) {
            if (line.startsWith("VmRSS:")) return Long.parseLong(line.replaceAll("[^0-9]", ""));
        }
        throw new IllegalStateException("no VmRSS");
    }

    /** Acceptance: within 5 % of the value after the second cycle. */
    @Test
    public void lifecycleMemoryReturnsAfterTwentyCycles() throws Exception {
        File model = requireLifecycleModel(targetContext());
        String backend = supportedBackends().get(0);
        long afterSecond = 0;
        long last = 0;
        for (int cycle = 1; cycle <= 20; cycle++) {
            SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
            try {
                loadLifecycleSession(manager, model, backend);
                generateShort(manager, model, backend);
            } finally {
                manager.destroy();
            }
            Runtime.getRuntime().gc();
            Thread.sleep(50);
            last = residentKib();
            if (cycle == 2) afterSecond = last;
        }
        Log.i(TAG, "MEMORY KiB after cycle 2: " + afterSecond + ", after cycle 20: " + last);
        assertTrue("resident memory grew from " + afterSecond + " to " + last + " KiB",
            last <= afterSecond * 105 / 100);
    }

    /** An invalid GGUF must fail cleanly and leave the manager able to load a valid model. */
    @Test
    public void invalidModelFailsCleanlyThenValidModelLoads() throws Exception {
        Context ctx = targetContext();
        File valid = requireLifecycleModel(ctx);
        String backend = supportedBackends().get(0);
        File cacheDir = ctx.getCacheDir();
        if (!cacheDir.exists() && !cacheDir.mkdirs()) {
            fail("could not create cache dir for invalid model test");
        }
        File garbage = new File(cacheDir, "bmllm-invalid-garbage.gguf");
        File truncated = new File(cacheDir, "bmllm-invalid-truncated.gguf");
        try {
            try (OutputStream out = new FileOutputStream(garbage)) {
                out.write("this is not a gguf model\n".getBytes(StandardCharsets.UTF_8));
            }
            try (OutputStream out = new FileOutputStream(truncated)) {
                // Valid GGUF magic and version, but truncated before any counts/metadata.
                out.write(new byte[] { 'G', 'G', 'U', 'F', 3, 0, 0, 0 });
            }
            SessionManager manager = new SessionManager(JniNativeEngine.INSTANCE);
            try {
                for (File bad : new File[] { garbage, truncated }) {
                    Throwable failure = null;
                    try {
                        manager.loadModel(
                            bad.getAbsolutePath(),
                            bad.getName(),
                            backend,
                            lifecycleParams(backend),
                            notCancelled()
                        );
                    } catch (Throwable t) {
                        failure = t;
                    }
                    assertNotNull("invalid model must fail cleanly: " + bad.getName(), failure);
                    assertTrue("invalid model error must be a RuntimeException, got " + failure.getClass().getName(),
                        failure instanceof RuntimeException);
                    String message = failure.getMessage();
                    assertNotNull("invalid model error must carry a message", message);
                    assertFalse("invalid model error message must not be empty", message.trim().isEmpty());
                    assertFalse("failed load must not leave a model loaded", manager.snapshot().getModelLoaded());
                    assertFalse("failed load must not leave a session ready", manager.snapshot().getSessionReady());
                    Log.i(TAG, "INVALID_MODEL " + bad.getName() + " -> " + message);
                }
                loadLifecycleSession(manager, valid, backend);
                JSONObject stats = generateShort(manager, valid, backend);
                assertTrue("valid model must generate after invalid model failures", stats.getInt("generated") > 0);
            } finally {
                manager.destroy();
            }
        } finally {
            //noinspection ResultOfMethodCallIgnored
            garbage.delete();
            //noinspection ResultOfMethodCallIgnored
            truncated.delete();
        }
    }

    /** Open and free the stories260K model 20 times; every open must succeed. */
    @Test
    public void repeatedOpenCloseStories260KTwentyTimes() throws Exception {
        Context ctx = targetContext();
        File model = requireLifecycleModel(ctx);
        Assume.assumeTrue("repeated open/close test expects a stories260K model, got " + model.getName(),
            model.getName().contains("stories260K"));
        for (int i = 1; i <= 20; i++) {
            long handle = NativeBridge.nativeOpenModel(model.getAbsolutePath());
            try {
                assertTrue("open #" + i + " returned a null handle", handle != 0L);
                JSONObject info = new JSONObject(NativeBridge.nativeModelInfo(handle));
                assertNotNull("open #" + i + " model info must contain config", info.optJSONObject("config"));
            } finally {
                NativeBridge.nativeFreeModel(handle);
            }
        }
        Log.i(TAG, "REPEATED_OPEN_CLOSE 20 cycles ok for " + model.getName());
    }

    private static String readText(File file) throws Exception {
        try (InputStream in = new FileInputStream(file)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[1 << 16];
            while (true) {
                int n = in.read(buf);
                if (n <= 0) break;
                out.write(buf, 0, n);
            }
            return out.toString(StandardCharsets.UTF_8.name());
        }
    }

    private static long modelMaxSeqLen(long handle) throws Exception {
        JSONObject info = new JSONObject(NativeBridge.nativeModelInfo(handle));
        return info.getJSONObject("config").getLong("max_seq_len");
    }

    private static int contextUsed(long session) throws Exception {
        JSONObject metrics = new JSONObject(NativeBridge.nativeMetrics(session));
        return metrics.getJSONObject("inference").getInt("context_used");
    }

    private static JSONObject generate(long session, String prompt, int maxTokens, boolean stopAtEos,
                                       int[] callbackCount) throws Exception {
        final int[] callbacks = new int[1];
        String statsJson = NativeBridge.nativeGenerate(
            session,
            prompt,
            maxTokens,
            0.0f,
            0,
            1.0f,
            0L,
            stopAtEos,
            new AnswerOnlyCallback() {
                @Override
                public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                    long prefillNs, int decodeTokens, long decodeNs, int position) {
                    callbacks[0]++;
                }
            }
        );
        if (callbackCount != null) callbackCount[0] = callbacks[0];
        return new JSONObject(statsJson);
    }

    /**
     * Returns a model whose llama.context_length is at least 1024. A copy of
     * the small test model is patched in app-private storage when needed (same
     * approach as the earlier manual extended-context test copy); the patch
     * only changes the GGUF metadata value and is deleted after the test.
     */
    private static File ensureExtendedModel(Context ctx, File base) throws Exception {
        long probe = NativeBridge.nativeOpenModel(base.getAbsolutePath());
        long maxSeq;
        try {
            maxSeq = modelMaxSeqLen(probe);
        } finally {
            NativeBridge.nativeFreeModel(probe);
        }
        if (maxSeq >= 1024) return base;

        // Probe the metadata key and patch it in a copy.
        byte[] bytes;
        try (InputStream in = new FileInputStream(base)) {
            bytes = in.readAllBytes();
        }
        ByteBuffer buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
        int magic = buf.getInt(0);
        if (magic != 0x46554747) throw new IllegalStateException("not a GGUF file: " + base);
        int version = buf.getInt(4);
        if (version < 2 || version > 3) throw new IllegalStateException("unsupported GGUF version " + version);
        long kvCount = buf.getLong(16);
        int pos = 24;
        boolean patched = false;
        for (long i = 0; i < kvCount; i++) {
            long keyLen = buf.getLong(pos);
            pos += 8;
            if (keyLen < 0 || keyLen > bytes.length - pos) throw new IllegalStateException("bad key length");
            String key = new String(bytes, pos, (int) keyLen, StandardCharsets.UTF_8);
            pos += (int) keyLen;
            int type = buf.getInt(pos);
            pos += 4;
            if ("llama.context_length".equals(key)) {
                if (type == 4 || type == 5) {
                    buf.putInt(pos, 2048);
                } else if (type == 10 || type == 11) {
                    buf.putLong(pos, 2048L);
                } else {
                    throw new IllegalStateException("unexpected llama.context_length type " + type);
                }
                patched = true;
                break;
            }
            pos = skipGgufValue(bytes, buf, pos, type);
        }
        if (!patched) throw new IllegalStateException("llama.context_length metadata key not found in " + base);
        File modelsDir = new File(ctx.getFilesDir(), "models");
        modelsDir.mkdirs();
        File out = new File(modelsDir, "bmllm-extended-regression-test.gguf");
        try (OutputStream os = new FileOutputStream(out)) {
            os.write(bytes);
        }
        return out;
    }

    private static int skipGgufValue(byte[] bytes, ByteBuffer buf, int pos, int type) {
        switch (type) {
            case 0: // UINT8
            case 1: // INT8
            case 7: // BOOL
                return pos + 1;
            case 2: // UINT16
            case 3: // INT16
                return pos + 2;
            case 4: // UINT32
            case 5: // INT32
            case 6: // FLOAT32
                return pos + 4;
            case 10: // UINT64
            case 11: // INT64
            case 12: // FLOAT64
                return pos + 8;
            case 8: { // STRING
                long len = buf.getLong(pos);
                if (len < 0 || len > bytes.length - (pos + 8)) {
                    throw new IllegalStateException("bad GGUF string length");
                }
                return pos + 8 + (int) len;
            }
            case 9: { // ARRAY
                int elemType = buf.getInt(pos);
                long count = buf.getLong(pos + 4);
                int p = pos + 12;
                if (count < 0 || count > 1_000_000_000L) {
                    throw new IllegalStateException("bad GGUF array length");
                }
                for (long i = 0; i < count; i++) {
                    p = skipGgufValue(bytes, buf, p, elemType);
                }
                return p;
            }
            default:
                throw new IllegalStateException("unknown GGUF metadata type " + type);
        }
    }

    @Test
    public void longGenerationExceeds512Tokens() throws Exception {
        Context ctx = targetContext();
        File base = findBaseModel(ctx);
        File extended = ensureExtendedModel(ctx, base);
        boolean deleteAfter = !extended.equals(base);
        long handle = NativeBridge.nativeOpenModel(extended.getAbsolutePath());
        try {
            assertTrue("extended model context must fit >512 tokens", modelMaxSeqLen(handle) >= 1024);
            long session = NativeBridge.nativeCreateSession(handle, 1024, 4, "aarch64");
            try {
                int[] prompt = NativeBridge.nativeTokenize(
                    handle,
                    "Once upon a time there was a small lighthouse on a windy island.",
                    true
                );
                assertTrue(prompt.length > 0);
                final int[] callbacks = new int[1];
                final int[] lastPosition = new int[1];
                final StringBuilder pieces = new StringBuilder();
                long started = System.currentTimeMillis();
                String statsJson = NativeBridge.nativeGenerate(
                    session,
                    "Once upon a time there was a small lighthouse on a windy island.",
                    600,
                    0.0f,
                    0,
                    1.0f,
                    0L,
                    false,
                    new AnswerOnlyCallback() {
                        @Override
                        public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                            long prefillNs, int decodeTokens, long decodeNs, int position) {
                            callbacks[0]++;
                            lastPosition[0] = position;
                            if (pieces.length() < 256) pieces.append(piece);
                        }
                    }
                );
                long elapsedMs = System.currentTimeMillis() - started;
                JSONObject stats = new JSONObject(statsJson);
                Log.i(TAG, "longGeneration callbacks=" + callbacks[0] + " generated="
                    + stats.optInt("generated", -1) + " elapsedMs=" + elapsedMs
                    + " position=" + lastPosition[0]);
                assertTrue("expected >512 token callbacks in one nativeGenerate frame, got " + callbacks[0],
                    callbacks[0] > 512);
                assertEquals("callback count must equal generated count", callbacks[0],
                    stats.optInt("generated", -1));
                assertEquals("all 600 requested tokens should be generated", 600, callbacks[0]);
                assertTrue("streamed text should be non-empty", pieces.length() > 0);
                assertFalse("context must not be exhausted with ctx=1024", stats.optBoolean("context_exhausted", true));
                // Shared telemetry after the long generation.
                JSONObject metrics = new JSONObject(NativeBridge.nativeMetrics(session));
                assertTrue(metrics.getBoolean("session_active"));
                assertEquals(600, metrics.getJSONObject("inference").getInt("generated_tokens"));
                assertTrue(metrics.getJSONObject("inference").getDouble("decode_tok_s") > 0.0);
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
            if (deleteAfter && extended.exists()) {
                //noinspection ResultOfMethodCallIgnored
                extended.delete();
            }
        }
    }

    @Test
    public void multiTurnReusesKvCache() throws Exception {
        Context ctx = targetContext();
        File model = findBaseModel(ctx);
        long handle = NativeBridge.nativeOpenModel(model.getAbsolutePath());
        try {
            JSONObject info = new JSONObject(NativeBridge.nativeModelInfo(handle));
            assertEquals("expected a raw-continuation test model (stories260K)", "raw",
                info.optString("chat_template"));
            boolean addBos = info.optBoolean("add_bos", true);
            long session = NativeBridge.nativeCreateSession(handle, 128, 4, "aarch64");
            try {
                String turn1 = "Once upon a time";
                int p1 = NativeBridge.nativeTokenize(handle, turn1, addBos).length;
                JSONObject s1 = generate(session, turn1, 8, false, null);
                assertEquals(8, s1.getInt("generated"));
                assertEquals("raw template has no end-of-turn token", p1 + 8, s1.getInt("position"));
                assertEquals(p1 + 8, s1.getInt("boundary"));
                int c1 = contextUsed(session);
                assertEquals(p1 + 8, c1);

                String turn2 = "The little boy played";
                int p2 = NativeBridge.nativeTokenize(handle, turn2, false).length;
                JSONObject s2 = generate(session, turn2, 8, false, null);
                assertEquals(8, s2.getInt("generated"));
                assertFalse(s2.optBoolean("cancelled", true));
                int c2 = contextUsed(session);
                assertEquals("turn 2 must only append the new turn's tokens to the KV cache",
                    c1 + p2 + 8, c2);
                assertEquals(c2, s2.getInt("position"));
                assertEquals(c2, s2.getInt("boundary"));

                String turn3 = "He was very happy";
                int p3 = NativeBridge.nativeTokenize(handle, turn3, false).length;
                JSONObject s3 = generate(session, turn3, 8, false, null);
                assertEquals(8, s3.getInt("generated"));
                int c3 = contextUsed(session);
                assertEquals("turn 3 must only append the new turn's tokens to the KV cache",
                    c2 + p3 + 8, c3);
                Log.i(TAG, "multiTurn context_used c1=" + c1 + " c2=" + c2 + " c3=" + c3
                    + " (p2=" + p2 + ", p3=" + p3 + ")");
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
    }

    @Test
    public void newConversationResetsContext() throws Exception {
        Context ctx = targetContext();
        File model = findBaseModel(ctx);
        long handle = NativeBridge.nativeOpenModel(model.getAbsolutePath());
        try {
            JSONObject info = new JSONObject(NativeBridge.nativeModelInfo(handle));
            boolean addBos = info.optBoolean("add_bos", true);
            long session = NativeBridge.nativeCreateSession(handle, 128, 4, "aarch64");
            try {
                String prompt = "Once upon a time";
                int p = NativeBridge.nativeTokenize(handle, prompt, addBos).length;
                generate(session, prompt, 8, false, null);
                int before = contextUsed(session);
                assertEquals(p + 8, before);
                assertTrue(before > 0);

                NativeBridge.nativeReset(session);
                JSONObject metrics = new JSONObject(NativeBridge.nativeMetrics(session));
                assertEquals("New conversation must reset context to 0", 0,
                    metrics.getJSONObject("inference").getInt("context_used"));
                JSONObject resetStats = new JSONObject(NativeBridge.nativeStats(session));
                assertEquals(0, resetStats.getInt("position"));
                assertEquals(0, resetStats.getInt("boundary"));
                assertEquals(0, resetStats.getInt("generated"));

                generate(session, prompt, 8, false, null);
                assertEquals("first turn after reset starts from 0 again", before, contextUsed(session));
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
    }

    @Test
    public void cancelMidDecodeCommitsPartialAndContinues() throws Exception {
        Context ctx = targetContext();
        File base = findBaseModel(ctx);
        File extended = ensureExtendedModel(ctx, base);
        boolean deleteAfter = !extended.equals(base);
        long handle = NativeBridge.nativeOpenModel(extended.getAbsolutePath());
        try {
            long session = NativeBridge.nativeCreateSession(handle, 1024, 4, "aarch64");
            try {
                generate(session, "Once upon a time", 8, false, null);
                int c1 = contextUsed(session);
                assertTrue(c1 > 0);
                int p2 = NativeBridge.nativeTokenize(handle, "The little boy", false).length;

                final long sessionRef = session;
                Thread canceller = new Thread(() -> {
                    try {
                        Thread.sleep(15);
                    } catch (InterruptedException ignored) {
                        return;
                    }
                    NativeBridge.nativeCancel(sessionRef);
                }, "bmllm-cancel-decode");
                canceller.start();
                int[] callbacks = new int[1];
                JSONObject cancelledStats = generate(session, "The little boy", 800, false, callbacks);
                canceller.join();
                assertTrue("mid-decode cancel must be reported", cancelledStats.optBoolean("cancelled", false));
                assertTrue("cancel should interrupt before 800 tokens", cancelledStats.getInt("generated") < 800);
                int generated = cancelledStats.getInt("generated");
                assertTrue("cancel should land after at least one decoded token", generated > 0);
                assertEquals("committed partial outcome must be reported", "committed_partial",
                    cancelledStats.optString("cancel_outcome"));
                assertEquals("committed assistant tokens must equal generated tokens",
                    generated, cancelledStats.getInt("cancel_assistant_tokens"));
                assertEquals("every emitted token must be committed", callbacks[0], generated);
                int committedContext = c1 + p2 + generated;
                assertEquals("cancelled partial turn must be committed (raw template has no EOT)",
                    committedContext, contextUsed(session));
                assertEquals(committedContext, cancelledStats.getInt("position"));
                assertEquals(committedContext, cancelledStats.getInt("boundary"));
                JSONObject live = new JSONObject(NativeBridge.nativeMetrics(session));
                assertEquals("committed_partial", live.optString("cancel_outcome"));
                assertEquals(generated, live.getInt("cancel_assistant_tokens"));

                String next = "He was very happy";
                int p = NativeBridge.nativeTokenize(handle, next, false).length;
                JSONObject continued = generate(session, next, 8, false, null);
                assertFalse(continued.optBoolean("cancelled", true));
                assertEquals(8, continued.getInt("generated"));
                assertEquals(committedContext + p + 8, contextUsed(session));
                Log.i(TAG, "cancelMidDecode generated=" + generated
                    + " callbacks=" + callbacks[0] + " p2=" + p2
                    + " committed_context=" + committedContext
                    + " continued_context=" + contextUsed(session));
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
            if (deleteAfter && extended.exists()) {
                //noinspection ResultOfMethodCallIgnored
                extended.delete();
            }
        }
    }

    /**
     * H14-1: the text emitted to the UI callback must have exactly the same
     * token count as the partial assistant turn committed to KV by cancel.
     */
    @Test
    public void cancelledPartialUiTokensMatchCommittedAssistantTokens() throws Exception {
        Context ctx = targetContext();
        File base = findBaseModel(ctx);
        File extended = ensureExtendedModel(ctx, base);
        boolean deleteAfter = !extended.equals(base);
        long handle = NativeBridge.nativeOpenModel(extended.getAbsolutePath());
        try {
            long session = NativeBridge.nativeCreateSession(handle, 1024, 4, "aarch64");
            try {
                generate(session, "Once upon a time", 8, false, null);
                int c1 = contextUsed(session);
                int p2 = NativeBridge.nativeTokenize(handle, "The little boy", false).length;
                final long sessionRef = session;
                Thread canceller = new Thread(() -> {
                    try {
                        Thread.sleep(15);
                    } catch (InterruptedException ignored) {
                        return;
                    }
                    NativeBridge.nativeCancel(sessionRef);
                }, "bmllm-cancel-ui-parity");
                canceller.start();
                final int[] uiTokens = new int[1];
                final StringBuilder uiText = new StringBuilder();
                String statsJson = NativeBridge.nativeGenerate(
                    session,
                    "The little boy",
                    800,
                    0.0f,
                    0,
                    1.0f,
                    0L,
                    false,
                    new AnswerOnlyCallback() {
                        @Override
                        public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                            long prefillNs, int decodeTokens, long decodeNs, int position) {
                            uiTokens[0]++;
                            uiText.append(piece);
                        }
                    }
                );
                canceller.join();
                JSONObject stats = new JSONObject(statsJson);
                assertTrue(stats.optBoolean("cancelled", false));
                assertEquals("committed_partial", stats.optString("cancel_outcome"));
                int committedAssistantTokens = stats.getInt("cancel_assistant_tokens");
                assertTrue(committedAssistantTokens > 0);
                assertEquals("UI callback tokens must equal committed assistant tokens",
                    committedAssistantTokens, uiTokens[0]);
                assertEquals("generated stat must equal UI callback tokens",
                    uiTokens[0], stats.getInt("generated"));
                assertTrue("UI text must be non-empty", uiText.length() > 0);
                int committedContext = c1 + p2 + committedAssistantTokens;
                assertEquals(committedContext, stats.getInt("position"));
                assertEquals(committedContext, stats.getInt("boundary"));
                assertEquals(committedContext, contextUsed(session));
                // The next turn continues from the committed partial turn.
                String next = "He was very happy";
                int p3 = NativeBridge.nativeTokenize(handle, next, false).length;
                JSONObject continued = generate(session, next, 8, false, null);
                assertEquals(8, continued.getInt("generated"));
                assertEquals(committedContext + p3 + 8, contextUsed(session));
                Log.i(TAG, "cancelledPartialParity uiTokens=" + uiTokens[0]
                    + " committedAssistantTokens=" + committedAssistantTokens
                    + " position=" + stats.getInt("position")
                    + " continuedContext=" + contextUsed(session));
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
            if (deleteAfter && extended.exists()) {
                //noinspection ResultOfMethodCallIgnored
                extended.delete();
            }
        }
    }

    @Test
    public void cancelMidPrefillRollsBackAndContinues() throws Exception {
        Context ctx = targetContext();
        File base = findBaseModel(ctx);
        File extended = ensureExtendedModel(ctx, base);
        boolean deleteAfter = !extended.equals(base);
        long handle = NativeBridge.nativeOpenModel(extended.getAbsolutePath());
        try {
            long session = NativeBridge.nativeCreateSession(handle, 1024, 4, "aarch64");
            try {
                generate(session, "Once upon a time", 8, false, null);
                int c1 = contextUsed(session);
                assertTrue(c1 > 0);

                StringBuilder sb = new StringBuilder();
                int longTokens = 0;
                while (longTokens < 850) {
                    for (int i = 0; i < 8; i++) {
                        sb.append("the little lighthouse on a windy island ");
                    }
                    longTokens = NativeBridge.nativeTokenize(handle, sb.toString(), false).length;
                    if (c1 + longTokens + 8 > 1024) break;
                }
                assertTrue("long prompt should fit", c1 + longTokens + 8 <= 1024);
                assertTrue("long prompt should be long enough for mid-prefill cancel", longTokens > 600);

                final long sessionRef = session;
                Thread canceller = new Thread(() -> {
                    try {
                        Thread.sleep(20);
                    } catch (InterruptedException ignored) {
                        return;
                    }
                    NativeBridge.nativeCancel(sessionRef);
                }, "bmllm-cancel-prefill");
                canceller.start();
                JSONObject cancelledStats = generate(session, sb.toString(), 8, false, null);
                canceller.join();
                assertTrue("mid-prefill cancel must be reported", cancelledStats.optBoolean("cancelled", false));
                assertEquals("prefill cancel outcome must be rolled_back", "rolled_back",
                    cancelledStats.optString("cancel_outcome"));
                assertEquals(0, cancelledStats.getInt("cancel_assistant_tokens"));
                assertEquals("cancelled prefill must roll back to the last committed boundary",
                    c1, contextUsed(session));
                assertEquals(c1, cancelledStats.getInt("position"));
                assertEquals(c1, cancelledStats.getInt("boundary"));
                int prefilled = cancelledStats.optInt("prefill_tokens", -1);
                assertTrue("cancel should land during prefill (" + prefilled + " of " + longTokens + ")",
                    prefilled < longTokens);

                String next = "A small ball";
                int p = NativeBridge.nativeTokenize(handle, next, false).length;
                JSONObject continued = generate(session, next, 8, false, null);
                assertFalse(continued.optBoolean("cancelled", true));
                assertEquals(8, continued.getInt("generated"));
                assertEquals(c1 + p + 8, contextUsed(session));
                Log.i(TAG, "cancelMidPrefill prefilled=" + prefilled + "/" + longTokens
                    + " generated=" + cancelledStats.getInt("generated")
                    + " rollback_context=" + c1 + " continued_context=" + contextUsed(session));
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
            if (deleteAfter && extended.exists()) {
                //noinspection ResultOfMethodCallIgnored
                extended.delete();
            }
        }
    }

    @Test
    public void nativeMetricsReportsSharedTelemetry() throws Exception {
        Context ctx = targetContext();
        File model = findBaseModel(ctx);
        long handle = NativeBridge.nativeOpenModel(model.getAbsolutePath());
        try {
            JSONObject info = new JSONObject(NativeBridge.nativeModelInfo(handle));
            long maxSeq = info.getJSONObject("config").getLong("max_seq_len");
            int ctxLen = (int) Math.min(128, maxSeq);
            long session = NativeBridge.nativeCreateSession(handle, ctxLen, 2, "aarch64");
            try {
                int[] prompt = NativeBridge.nativeTokenize(handle, "Once upon a time", true);
                assertTrue(prompt.length > 0);
                assertTrue(prompt.length + 8 <= ctxLen);
                final int[] callbacks = new int[1];
                String statsJson = NativeBridge.nativeGenerate(
                    session, "Once upon a time", 8, 0.0f, 0, 1.0f, 0L, false,
                    new AnswerOnlyCallback() {
                        @Override
                        public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                            long prefillNs, int decodeTokens, long decodeNs, int position) {
                            callbacks[0]++;
                        }
                    }
                );
                assertTrue(callbacks[0] > 1);
                JSONObject stats = new JSONObject(statsJson);
                assertFalse("ITL p50 is measured after the second token", stats.isNull("itl_p50_ms"));

                JSONObject root = new JSONObject(NativeBridge.nativeMetrics(session));
                assertTrue(root.getBoolean("session_active"));
                assertTrue(root.getString("backend").contains("aarch64"));
                assertEquals(2, root.getInt("workers"));
                assertEquals(2, root.getInt("configured_workers"));
                assertTrue(root.isNull("cancel_outcome"));
                assertEquals(0, root.getInt("cancel_assistant_tokens"));
                assertEquals(ctxLen, root.getInt("context_len"));

                JSONObject inf = root.getJSONObject("inference");
                for (String key : new String[]{
                    "prefill_tok_s", "decode_tok_s", "e2e_tok_s", "ttft_ms", "itl_p50_ms",
                    "itl_p95_ms", "render_ms_per_token", "idle_ms", "generated_tokens",
                    "context_used", "context_limit", "active_workers"
                }) {
                    assertTrue("missing InferenceMetrics field " + key, inf.has(key));
                }
                assertTrue(inf.getDouble("prefill_tok_s") > 0.0);
                assertTrue(inf.getDouble("decode_tok_s") > 0.0);
                assertTrue(inf.getDouble("ttft_ms") > 0.0);
                assertFalse(inf.isNull("itl_p50_ms"));
                assertFalse(inf.isNull("itl_p95_ms"));
                assertTrue(inf.isNull("e2e_tok_s"));
                assertTrue(inf.isNull("render_ms_per_token"));
                assertTrue(inf.isNull("idle_ms"));
                assertEquals(8, inf.getInt("generated_tokens"));
                assertEquals(2, inf.getInt("active_workers"));

                JSONObject mem = root.getJSONObject("memory");
                for (String key : new String[]{
                    "weights_bytes", "kv_cache_bytes", "scratch_bytes", "engine_peak_bytes",
                    "engine_current_bytes", "framebuffer_bytes", "kernel_runtime_bytes",
                    "firmware_reserved_bytes", "heap_free_bytes", "heap_total_bytes", "storage"
                }) {
                    assertTrue("missing MemoryBreakdown field " + key, mem.has(key));
                }
                assertEquals(info.getLong("weight_bytes"), mem.getLong("weights_bytes"));
                assertTrue(mem.getLong("kv_cache_bytes") > 0);
                assertTrue(mem.getLong("scratch_bytes") > 0);
                assertTrue(mem.getLong("engine_current_bytes") > 0);
                assertTrue(mem.getLong("engine_peak_bytes") >= mem.getLong("engine_current_bytes"));
                assertTrue(mem.isNull("framebuffer_bytes"));

                JSONArray cpus = root.getJSONArray("cpus");
                assertTrue("at least one CPU should be discovered from sysfs", cpus.length() > 0);
                JSONObject cpu0 = cpus.getJSONObject(0);
                assertTrue(cpu0.has("id"));
                assertTrue(cpu0.has("cur_khz"));
                assertTrue(cpu0.has("policy"));

                JSONObject none = new JSONObject(NativeBridge.nativeMetrics(0));
                assertFalse(none.getBoolean("session_active"));
                assertTrue(none.getJSONObject("inference").isNull("prefill_tok_s"));
                assertTrue(none.getJSONObject("memory").isNull("weights_bytes"));
                assertTrue(none.has("engine_peak_bytes") || none.getJSONObject("memory").has("engine_peak_bytes"));
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
    }

    @Test
    public void settingsValidationRejectsInvalidCombinations() {
        AppSettings valid = new AppSettings(
            0.0f, 0, 1.0f, 0L, 512, 4, "aarch64", 128, 32, 64, 1, 3, true, "system", false, false
        );
        assertNull(SettingsValidationKt.validateSettings(valid, null));
        assertNotNull(SettingsValidationKt.validateSettings(valid, 128));
        // context beyond model max_seq_len
        assertNotNull(SettingsValidationKt.validateSettings(
            new AppSettings(0.0f, 0, 1.0f, 0L, 1024, 4, "aarch64", 128, 32, 64, 1, 3, true, "system", false, false),
            128
        ));
        // invalid top_p
        assertNotNull(SettingsValidationKt.validateSettings(
            new AppSettings(0.0f, 0, 0.0f, 0L, 512, 4, "aarch64", 128, 32, 64, 1, 3, true, "system", false, false),
            null
        ));
        // invalid workers
        assertNotNull(SettingsValidationKt.validateSettings(
            new AppSettings(0.0f, 0, 1.0f, 0L, 512, 0, "aarch64", 128, 32, 64, 1, 3, true, "system", false, false),
            null
        ));
        // unknown backend
        assertNotNull(SettingsValidationKt.validateSettings(
            new AppSettings(0.0f, 0, 1.0f, 0L, 512, 4, "neon", 128, 32, 64, 1, 3, true, "system", false, false),
            null
        ));
        // benchmark prompt+output exceeds context
        assertNotNull(SettingsValidationKt.validateSettings(
            new AppSettings(0.0f, 0, 1.0f, 0L, 64, 4, "aarch64", 128, 32, 64, 1, 3, true, "system", false, false),
            null
        ));
    }

    @Test
    public void exportVerificationRequiresExactBytes() {
        byte[] payload = "{\"schema_version\":1}\n".getBytes(StandardCharsets.UTF_8);
        assertTrue(ExportVerification.INSTANCE.matches(payload, payload.clone()));
        assertFalse(ExportVerification.INSTANCE.matches(payload, "{}".getBytes(StandardCharsets.UTF_8)));
        assertFalse(ExportVerification.INSTANCE.matches(payload, null));
    }
}
