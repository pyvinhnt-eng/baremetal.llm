package org.baremetal.llm.bench;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Context;
import android.os.Bundle;
import android.util.Base64;
import android.util.Log;

import org.json.JSONObject;
import org.junit.AssumptionViolatedException;
import org.baremetal.llm.AndroidRegressionTest;
import org.baremetal.llm.engine.BenchRunner;
import org.baremetal.llm.engine.NativeBenchRequest;
import org.baremetal.llm.AnswerOnlyCallback;
import org.baremetal.llm.engine.NativeBridge;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Headless benchmark entry point for `adb shell am instrument -w`.
 *
 * Runs in the target app process with the target app's UID, so it can read and
 * write app-private storage without root and without adding any exported
 * surface to the release app. Config is passed as JSON via `-e config <json>`,
 * `-e config_b64 <base64>` or `-e config_path <path>`.
 */
public class BenchInstrumentation extends Instrumentation {
    private Bundle launchArgs;
    private boolean testMode;

    private static boolean hasConfig(Bundle args) {
        if (args == null) return false;
        String inline = args.getString("config");
        String encoded = args.getString("config_b64");
        String path = args.getString("config_path");
        return (inline != null && !inline.isEmpty())
            || (encoded != null && !encoded.isEmpty())
            || (path != null && !path.isEmpty());
    }

    @Override
    public void onCreate(Bundle arguments) {
        launchArgs = arguments;
        testMode = !hasConfig(arguments);
        super.onCreate(arguments);
        start();
    }

    @Override
    public void onStart() {
        if (testMode) {
            runRegressionTests();
            return;
        }
        Bundle results = new Bundle();
        boolean ok = false;
        try {
            Context ctx = getTargetContext();
            JSONObject config = new JSONObject(loadConfig(launchArgs));
            String op = config.optString("op", "bench");
            Map<String, String> extra;
            if ("prepare".equals(op)) {
                extra = prepare(ctx, config);
            } else if ("bench".equals(op)) {
                extra = bench(ctx, config);
            } else if ("stress".equals(op)) {
                extra = stress(ctx, config);
            } else {
                throw new IllegalArgumentException("unknown op: " + op + " (use prepare|bench|stress)");
            }
            for (Map.Entry<String, String> entry : extra.entrySet()) {
                results.putString(entry.getKey(), entry.getValue());
            }
            ok = true;
        } catch (Throwable t) {
            results.putString("error", t.getMessage() != null ? t.getMessage() : t.getClass().getSimpleName());
            results.putString("error_class", t.getClass().getName());
        }
        results.putString("ok", ok ? "true" : "false");
        finish(ok ? Activity.RESULT_OK : Activity.RESULT_CANCELED, results);
    }

    /**
     * Built-in instrumentation test run used when no headless config is
     * supplied: executes every @Test method of AndroidRegressionTest on the
     * device and reports pass/fail per test. (Avoids pulling AndroidX Test /
     * JUnit runners into the minified release test APK.)
     */
    private void runRegressionTests() {
        Bundle results = new Bundle();
        boolean ok = false;
        try {
            Context ctx = getTargetContext();
            AndroidRegressionTest.targetContext = ctx;
            AndroidRegressionTest.instrumentationArgs = launchArgs != null ? launchArgs : new Bundle();
            Class<?> cls = Class.forName("org.baremetal.llm.AndroidRegressionTest");
            Object instance = cls.getDeclaredConstructor().newInstance();
            Method[] methods = cls.getDeclaredMethods();
            Arrays.sort(methods, Comparator.comparing(Method::getName));
            List<String> passed = new ArrayList<>();
            List<String> failed = new ArrayList<>();
            List<String> skipped = new ArrayList<>();
            // Optional `-e only <method>`: run that one test (for example the
            // opt-in `chatPrefillTiming`); otherwise every @Test method.
            String only = AndroidRegressionTest.instrumentationArgs.getString("only");
            for (Method method : methods) {
                if (!method.isAnnotationPresent(org.junit.Test.class)) continue;
                if (only != null && !only.isEmpty() && !only.equals(method.getName())) continue;
                try {
                    method.invoke(instance);
                    passed.add(method.getName());
                    Log.i("BMLLM_TEST", "PASS " + method.getName());
                } catch (InvocationTargetException e) {
                    Throwable cause = e.getCause() != null ? e.getCause() : e;
                    if (cause instanceof AssumptionViolatedException) {
                        String detail = cause.getMessage() != null ? cause.getMessage() : "assumption failed";
                        skipped.add(method.getName() + " — " + detail);
                        Log.i("BMLLM_TEST", "SKIP " + method.getName() + " — " + detail);
                        continue;
                    }
                    String detail = cause.getClass().getSimpleName() + ": " + cause.getMessage();
                    failed.add(method.getName() + " — " + detail);
                    Log.e("BMLLM_TEST", "FAIL " + method.getName() + " — " + detail, cause);
                }
            }
            results.putString("tests_run", Integer.toString(passed.size() + failed.size() + skipped.size()));
            results.putString("tests_passed", Integer.toString(passed.size()));
            results.putString("tests_failed", Integer.toString(failed.size()));
            results.putString("tests_skipped", Integer.toString(skipped.size()));
            results.putString("passed", String.join(",", passed));
            results.putString("failed", String.join("; ", failed));
            results.putString("skipped", String.join("; ", skipped));
            ok = failed.isEmpty() && !passed.isEmpty();
            if (!ok && failed.isEmpty()) {
                results.putString("error", "no @Test methods found");
            }
        } catch (Throwable t) {
            results.putString("error", t.getMessage() != null ? t.getMessage() : t.getClass().getSimpleName());
            results.putString("error_class", t.getClass().getName());
        }
        results.putString("ok", ok ? "true" : "false");
        finish(ok ? Activity.RESULT_OK : Activity.RESULT_CANCELED, results);
    }

    private String loadConfig(Bundle args) throws Exception {
        if (args != null) {
            String inline = args.getString("config");
            if (inline != null && !inline.isEmpty()) return inline;
            String encoded = args.getString("config_b64");
            if (encoded != null && !encoded.isEmpty()) {
                return new String(Base64.decode(encoded, Base64.DEFAULT), StandardCharsets.UTF_8);
            }
            String path = args.getString("config_path");
            if (path != null && !path.isEmpty()) {
                return readText(new File(path));
            }
        }
        throw new IllegalArgumentException("missing -e config <json> (or config_b64 / config_path)");
    }

    private static String readText(File file) throws Exception {
        try (InputStream input = new FileInputStream(file)) {
            byte[] data = input.readAllBytes();
            return new String(data, StandardCharsets.UTF_8);
        }
    }

    private static String sha256(File file) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        try (InputStream input = new FileInputStream(file)) {
            byte[] buf = new byte[1 << 16];
            while (true) {
                int n = input.read(buf);
                if (n <= 0) break;
                digest.update(buf, 0, n);
            }
        }
        StringBuilder sb = new StringBuilder(64);
        for (byte b : digest.digest()) {
            sb.append(String.format("%02x", b & 0xff));
        }
        return sb.toString();
    }

    private static String safeName(String name) {
        String base = name.substring(name.lastIndexOf('/') + 1);
        base = base.replaceAll("[^A-Za-z0-9._-]", "_");
        if (base.isEmpty() || base.equals(".") || base.equals("..")) {
            throw new IllegalArgumentException("invalid file name");
        }
        return base;
    }

    private static File resolveModelPath(Context ctx, JSONObject config) {
        String model = config.optString("model", "");
        if (!model.isEmpty()) {
            return model.startsWith("/") ? new File(model) : new File(ctx.getFilesDir(), model);
        }
        String name = config.optString("model_name", "");
        if (!name.isEmpty()) {
            return new File(new File(ctx.getFilesDir(), "models"), safeName(name));
        }
        throw new IllegalArgumentException("config needs model or model_name");
    }

    private Map<String, String> prepare(Context ctx, JSONObject config) throws Exception {
        File dest = resolveModelPath(ctx, config);
        String sourcePath = config.optString("model_source", "");
        String expected = config.optString("model_sha256", "");
        File parent = dest.getParentFile();
        if (parent != null) parent.mkdirs();
        if (!sourcePath.isEmpty()) {
            File source = new File(sourcePath);
            boolean needCopy = !dest.exists() ||
                (!expected.isEmpty() && !sha256(dest).equalsIgnoreCase(expected));
            if (needCopy) {
                if (!source.canRead()) {
                    throw new IllegalStateException("cannot read model source: " + sourcePath);
                }
                File tmp = new File(parent, "." + dest.getName() + ".import-" + System.nanoTime() + ".tmp");
                try {
                    try (InputStream input = new FileInputStream(source);
                         OutputStream output = new FileOutputStream(tmp)) {
                        byte[] buf = new byte[1 << 16];
                        while (true) {
                            int n = input.read(buf);
                            if (n <= 0) break;
                            output.write(buf, 0, n);
                        }
                    }
                    if (tmp.length() == 0L) throw new IllegalStateException("model source is empty");
                    if (dest.exists() && !dest.delete()) {
                        throw new IllegalStateException("cannot replace " + dest.getAbsolutePath());
                    }
                    if (!tmp.renameTo(dest)) {
                        throw new IllegalStateException("cannot move model into " + dest.getAbsolutePath());
                    }
                } finally {
                    if (tmp.exists()) tmp.delete();
                }
            }
        }
        if (!dest.exists()) throw new IllegalStateException("model file not found: " + dest.getAbsolutePath());
        String actual = sha256(dest);
        if (!expected.isEmpty() && !actual.equalsIgnoreCase(expected)) {
            throw new IllegalStateException("model SHA-256 mismatch: expected " + expected + ", got " + actual);
        }
        long handle = NativeBridge.nativeOpenModel(dest.getAbsolutePath());
        String info;
        try {
            info = NativeBridge.nativeModelInfo(handle);
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
        Map<String, String> out = new LinkedHashMap<>();
        out.put("model_path", dest.getAbsolutePath());
        out.put("model_sha256", actual);
        out.put("model_bytes", Long.toString(dest.length()));
        out.put("model_info", info);
        return out;
    }

    /**
     * JNI local-reference regression path (H-A7): loops generate/reset until
     * at least total_tokens (default 2048) token callbacks have been delivered
     * through the per-token JNI callback. A leaked jstring local ref per token
     * would exhaust Android's ~512-entry local-ref table and abort the process.
     */
    private Map<String, String> stress(Context ctx, JSONObject config) throws Exception {
        File model = resolveModelPath(ctx, config);
        if (!model.exists()) throw new IllegalStateException("model file not found: " + model.getAbsolutePath());
        String expected = config.optString("model_sha256", "");
        String actual = sha256(model);
        if (!expected.isEmpty() && !actual.equalsIgnoreCase(expected)) {
            throw new IllegalStateException("model SHA-256 mismatch: expected " + expected + ", got " + actual);
        }
        int contextLen = config.optInt("context_len", 128);
        int workers = config.optInt("workers", 1);
        String backend = config.optString("backend", "aarch64");
        String promptText = config.optString("prompt_text", "Once upon a time there was a small lighthouse on a windy island.");
        int maxNew = config.optInt("max_new_tokens", 32);
        int target = config.optInt("total_tokens", 2048);
        float temperature = (float) config.optDouble("temperature", 0.0);
        int topK = config.optInt("top_k", 0);
        float topP = (float) config.optDouble("top_p", 1.0);
        long seed = config.optLong("seed", 0L);
        boolean stopAtEos = config.optBoolean("stop_at_eos", false);
        if (contextLen <= 0 || maxNew <= 0 || target <= 0) {
            throw new IllegalArgumentException("context_len, max_new_tokens and total_tokens must be >= 1");
        }
        long handle = NativeBridge.nativeOpenModelWithBackend(model.getAbsolutePath(), backend);
        try {
            int[] prompt = NativeBridge.nativeTokenize(handle, promptText, true);
            if (prompt.length == 0) throw new IllegalStateException("prompt tokenized to zero tokens");
            if (prompt.length + maxNew > contextLen) {
                throw new IllegalStateException("prompt tokens + max_new_tokens exceed context_len");
            }
            long session = NativeBridge.nativeCreateSession(handle, contextLen, workers, backend);
            try {
                long started = System.currentTimeMillis();
                int totalGenerated = 0;
                int totalCallbacks = 0;
                int iterations = 0;
                int maxIterations = (target / Math.max(maxNew, 1)) + 16;
                while (totalGenerated < target && iterations < maxIterations) {
                    NativeBridge.nativeReset(session);
                    final int[] callbacks = new int[1];
                    String statsJson = NativeBridge.nativeGenerate(
                        session,
                        promptText,
                        maxNew,
                        temperature,
                        topK,
                        topP,
                        seed,
                        stopAtEos,
                        new AnswerOnlyCallback() {
                            @Override
                            public void onToken(int tokenId, String piece, long ttftNs, int prefillTokens,
                                                long prefillNs, int decodeTokens, long decodeNs, int position) {
                                callbacks[0]++;
                            }
                        }
                    );
                    JSONObject stats = new JSONObject(statsJson);
                    int generated = stats.optInt("generated", callbacks[0]);
                    if (generated <= 0) {
                        throw new IllegalStateException("generate produced no tokens: " + statsJson);
                    }
                    totalGenerated += generated;
                    totalCallbacks += callbacks[0];
                    iterations++;
                }
                if (totalGenerated < target) {
                    throw new IllegalStateException("stress generated only " + totalGenerated + " tokens (< " + target + ")");
                }
                Map<String, String> out = new LinkedHashMap<>();
                out.put("ok", "true");
                out.put("total_generated", Integer.toString(totalGenerated));
                out.put("total_callbacks", Integer.toString(totalCallbacks));
                out.put("iterations", Integer.toString(iterations));
                out.put("max_new_tokens", Integer.toString(maxNew));
                out.put("elapsed_ms", Long.toString(System.currentTimeMillis() - started));
                out.put("model_sha256", actual);
                return out;
            } finally {
                NativeBridge.nativeFreeSession(session);
            }
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
    }

    private Map<String, String> bench(Context ctx, JSONObject config) throws Exception {
        File model = resolveModelPath(ctx, config);
        if (!model.exists()) throw new IllegalStateException("model file not found: " + model.getAbsolutePath());
        String expected = config.optString("model_sha256", "");
        String actual = sha256(model);
        if (!expected.isEmpty() && !actual.equalsIgnoreCase(expected)) {
            throw new IllegalStateException("model SHA-256 mismatch: expected " + expected + ", got " + actual);
        }
        int promptTokens = config.optInt("prompt_tokens", 0);
        int outputTokens = config.optInt("output_tokens", 0);
        int workers = config.optInt("workers", 1);
        int warmupRuns = config.optInt("warmup_runs", 1);
        int measuredRuns = config.optInt("measured_runs", 1);
        int contextLen = config.optInt("context_len", 0);
        if (promptTokens <= 0) throw new IllegalArgumentException("prompt_tokens must be >= 1");
        if (outputTokens <= 0) throw new IllegalArgumentException("output_tokens must be >= 1");
        if (workers <= 0) throw new IllegalArgumentException("workers must be >= 1");
        if (warmupRuns < 0) throw new IllegalArgumentException("warmup_runs must be >= 0");
        if (measuredRuns <= 0) throw new IllegalArgumentException("measured_runs must be >= 1");
        if (contextLen <= 0) throw new IllegalArgumentException("context_len must be >= 1");
        NativeBenchRequest req = new NativeBenchRequest(
            contextLen,
            workers,
            config.optString("backend", "aarch64"),
            promptTokens,
            outputTokens,
            warmupRuns,
            measuredRuns,
            (float) config.optDouble("temperature", 0.0),
            config.optInt("top_k", 0),
            (float) config.optDouble("top_p", 1.0),
            config.optLong("seed", 0L),
            config.optBoolean("stop_at_eos", false)
        );
        long handle = NativeBridge.nativeOpenModelWithBackend(model.getAbsolutePath(), req.getBackend());
        try {
            String recordJson = BenchRunner.INSTANCE.run(ctx, handle, req);
            JSONObject record = new JSONObject(recordJson);
            String failure = record.isNull("failure") ? null : record.optString("failure");
            if (failure != null) throw new IllegalStateException("benchmark failed: " + failure);
            String outputName = config.optString("output_file", "");
            if (outputName.isEmpty()) {
                outputName = "bench-android-" + System.currentTimeMillis() + ".json";
            }
            String fileName = safeName(outputName);
            File resultsDir = new File(ctx.getFilesDir(), "results");
            resultsDir.mkdirs();
            File outFile = new File(resultsDir, fileName);
            try (OutputStream output = new FileOutputStream(outFile)) {
                output.write((recordJson + "\n").getBytes(StandardCharsets.UTF_8));
            }
            Map<String, String> out = new LinkedHashMap<>();
            out.put("result_path", outFile.getAbsolutePath());
            out.put("record_json", recordJson);
            out.put("model_sha256", record.optString("model_sha256", ""));
            out.put("filename", fileName);
            return out;
        } finally {
            NativeBridge.nativeFreeModel(handle);
        }
    }
}
