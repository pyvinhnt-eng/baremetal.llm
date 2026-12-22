package org.baremetal.llm.engine

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

private class FakeNativeEngine : NativeEngine {
    data class ModelRec(
        val path: String,
        val backend: String,
        var freedCount: Int = 0,
    )

    data class SessionRec(
        val model: Long,
        val backend: String,
        val effectiveBackend: String,
        val contextLen: Int,
        val workers: Int,
        var freedCount: Int = 0,
        var activeGenerations: Int = 0,
        var cancelRequested: Boolean = false,
        var cancelCalls: Int = 0,
        var directCancelCalls: Int = 0,
        var resendCancelCalls: Int = 0,
        var activeReads: Int = 0,
        var poisoned: Boolean = false,
        var resetCalls: Int = 0,
    )

    /** Misuse of a handle; kept because the manager may swallow the error. */
    val violations = java.util.Collections.synchronizedList(mutableListOf<String>())
    private fun violation(message: String): AssertionError {
        violations += message
        return AssertionError(message)
    }

    /** Runs when generate starts, before it clears the cancel flag. */
    var beforeGenerateStarts: (() -> Unit)? = null
    var metricsEntered: CountDownLatch? = null
    var metricsGate: CountDownLatch? = null

    private val lock = ReentrantLock()
    private val generateCond = lock.newCondition()
    private var nextModel = 100L
    private var nextSession = 1000L

    val models = LinkedHashMap<Long, ModelRec>()
    val sessions = LinkedHashMap<Long, SessionRec>()
    val openModelCalls = mutableListOf<Pair<String, String>>()
    val createSessionCalls = mutableListOf<Triple<Long, String, SessionParams>>()
    val failingBackends = mutableSetOf<String>()
    val failingCreateBackends = mutableSetOf<String>()
    var nextGenerateError: Throwable? = null
    var zeroTokenGeneration = false

    private var blockNextGenerate = false
    private var nextManualRelease: CountDownLatch? = null
    private var nextGenerateEntered: CountDownLatch? = null

    var blockNextModelOpen = false
    var nextModelOpenEntered: CountDownLatch? = null
    var nextModelOpenGate: CountDownLatch? = null
    var blockNextSessionCreate = false
    var nextSessionCreateEntered: CountDownLatch? = null
    var nextSessionCreateGate: CountDownLatch? = null

    var generateCalls = 0
    var cancelCalls = 0
    var directCancelCalls = 0
    var resendCancelCalls = 0
    var resendCancelLatch: CountDownLatch? = null
    var modelFreeCalls = 0
    var sessionFreeCalls = 0

    fun armBlockingGenerate(entered: CountDownLatch, manualRelease: CountDownLatch? = null) {
        lock.withLock {
            blockNextGenerate = true
            nextGenerateEntered = entered
            nextManualRelease = manualRelease
        }
    }

    fun armBlockingModelOpen(entered: CountDownLatch, gate: CountDownLatch) {
        lock.withLock {
            blockNextModelOpen = true
            nextModelOpenEntered = entered
            nextModelOpenGate = gate
        }
    }

    fun armBlockingSessionCreate(entered: CountDownLatch, gate: CountDownLatch) {
        lock.withLock {
            blockNextSessionCreate = true
            nextSessionCreateEntered = entered
            nextSessionCreateGate = gate
        }
    }

    fun liveSessionCount(): Int = lock.withLock { sessions.values.count { it.freedCount == 0 } }

    fun allHandlesFreedOnce(): Boolean = lock.withLock {
        assertEquals(emptyList<String>(), violations.toList())
        models.values.all { it.freedCount == 1 } &&
            sessions.values.all { it.freedCount == 1 } &&
            models.isNotEmpty()
    }

    private fun effectiveBackend(requested: String): String = when (requested) {
        "aarch64" -> "aarch64-neon-dotprod"
        "ounpu" -> "ounpu"
        else -> requested
    }

    override fun openModelWithBackend(path: String, backend: String): Long {
        var gate: CountDownLatch? = null
        var entered: CountDownLatch? = null
        lock.withLock {
            if (blockNextModelOpen) {
                blockNextModelOpen = false
                entered = nextModelOpenEntered
                gate = nextModelOpenGate
            }
        }
        entered?.countDown()
        gate?.await()
        return lock.withLock {
            if (backend in failingBackends) {
                throw RuntimeException("unknown backend: $backend (use scalar|aarch64|ounpu)")
            }
            val handle = nextModel++
            models[handle] = ModelRec(path, backend)
            openModelCalls += path to backend
            handle
        }
    }

    override fun freeModel(handle: Long) {
        lock.withLock {
            val model = models[handle] ?: throw violation("freeModel on unknown handle $handle")
            if (model.freedCount != 0) {
                throw violation("double freeModel on $handle")
            }
            if (sessions.values.any { it.model == handle && it.freedCount == 0 }) {
                throw violation("freeModel while a session still uses handle $handle")
            }
            model.freedCount = 1
            modelFreeCalls++
        }
    }

    override fun modelInfo(handle: Long): String = lock.withLock {
        val model = models[handle] ?: throw violation("modelInfo on unknown handle $handle")
        if (model.freedCount != 0) throw violation("modelInfo on freed handle $handle")
        """{"name":"${model.path}","weight_bytes":1024,"config":{"max_seq_len":2048}}"""
    }

    override fun createSession(model: Long, contextLen: Int, workers: Int, backend: String): Long {
        var gate: CountDownLatch? = null
        var entered: CountDownLatch? = null
        lock.withLock {
            if (blockNextSessionCreate) {
                blockNextSessionCreate = false
                entered = nextSessionCreateEntered
                gate = nextSessionCreateGate
            }
        }
        entered?.countDown()
        gate?.await()
        return lock.withLock {
            val rec = models[model] ?: throw violation("createSession on unknown model $model")
            if (rec.freedCount != 0) throw violation("createSession on freed model $model")
            if (backend in failingCreateBackends) {
                throw RuntimeException("backend \"$backend\" requested but no accelerator factory is registered in this build")
            }
            val handle = nextSession++
            val params = SessionParams(contextLen, workers, backend)
            sessions[handle] = SessionRec(
                model = model,
                backend = backend,
                effectiveBackend = effectiveBackend(backend),
                contextLen = contextLen,
                workers = workers,
            )
            createSessionCalls += Triple(model, backend, params)
            handle
        }
    }

    override fun freeSession(handle: Long) {
        lock.withLock {
            val session = sessions[handle] ?: throw violation("freeSession on unknown handle $handle")
            if (session.freedCount != 0) {
                throw violation("double freeSession on $handle")
            }
            if (session.activeReads > 0) {
                throw violation("freeSession while nativeMetrics is still running on $handle")
            }
            if (session.activeGenerations > 0) {
                throw violation("freeSession while nativeGenerate is still running on $handle")
            }
            session.freedCount = 1
            sessionFreeCalls++
        }
    }

    override fun stats(session: Long): String = lock.withLock {
        val rec = sessions[session] ?: throw violation("stats on unknown session $session")
        if (rec.freedCount != 0) throw violation("stats on freed session $session")
        if (rec.poisoned) throw RuntimeException("session mutex poisoned")
        """{"backend":"${rec.effectiveBackend}","kv_cache_bytes":128,"scratch_bytes":64,"weight_bytes":1024}"""
    }

    override fun generate(
        session: Long,
        prompt: String,
        maxTokens: Int,
        temperature: Float,
        topK: Int,
        topP: Float,
        seed: Long,
        stopAtEos: Boolean,
        callback: NativeEngine.TokenCallback,
    ): String {
        var block = false
        var manual: CountDownLatch? = null
        var entered: CountDownLatch? = null
        var error: Throwable? = null
        beforeGenerateStarts?.also { beforeGenerateStarts = null }?.invoke()
        lock.withLock {
            val rec = sessions[session] ?: throw violation("generate on unknown session $session")
            if (rec.freedCount != 0) throw violation("generate on freed session $session")
            rec.activeGenerations++
            rec.cancelRequested = false
            generateCalls++
            if (blockNextGenerate) {
                block = true
                blockNextGenerate = false
                manual = nextManualRelease
                nextManualRelease = null
                entered = nextGenerateEntered
                nextGenerateEntered = null
            }
            error = nextGenerateError
            nextGenerateError = null
            if (error?.message?.contains("poisoned") == true) rec.poisoned = true
        }
        entered?.countDown()
        try {
            if (block) {
                if (manual != null) {
                    manual.await()
                } else {
                    lock.withLock {
                        while (!sessions.getValue(session).cancelRequested) {
                            generateCond.await()
                        }
                    }
                }
            }
            if (error != null) throw error
            val cancelled = lock.withLock {
                val rec = sessions.getValue(session)
                if (rec.freedCount != 0) throw violation("generate returned after free on $session")
                rec.cancelRequested
            }
            if (!cancelled && !zeroTokenGeneration) {
                callback.onToken(1, "x", 1L, 1, 1L, 1, 1L, 1)
            }
            return lock.withLock {
                val rec = sessions.getValue(session)
                when {
                    rec.cancelRequested ->
                        """{"cancelled":true,"backend":"${rec.effectiveBackend}","generated":0,"position":0}"""
                    zeroTokenGeneration ->
                        """{"cancelled":false,"backend":"${rec.effectiveBackend}","generated":0,"position":0}"""
                    else ->
                        """{"cancelled":false,"backend":"${rec.effectiveBackend}","generated":1,"position":1}"""
                }
            }
        } finally {
            lock.withLock {
                sessions.getValue(session).activeGenerations--
                generateCond.signalAll()
            }
        }
    }

    override fun cancel(handle: Long) {
        val fromResend = Thread.currentThread().name == STOP_RESEND_THREAD_NAME
        lock.withLock {
            val rec = sessions[handle] ?: throw violation("cancel on unknown session $handle")
            if (rec.freedCount != 0) throw violation("cancel on freed session $handle")
            rec.cancelCalls++
            cancelCalls++
            if (fromResend) {
                rec.resendCancelCalls++
                resendCancelCalls++
            } else {
                rec.directCancelCalls++
                directCancelCalls++
            }
            rec.cancelRequested = true
            generateCond.signalAll()
            if (fromResend) resendCancelLatch?.countDown()
        }
    }

    override fun setThinking(session: Long, enabled: Boolean) {
        lock.withLock {
            val rec = sessions[session] ?: throw violation("setThinking unknown $session")
            if (rec.freedCount != 0) throw violation("setThinking freed $session")
        }
    }

    override fun setTemplateHistory(session: Long, enabled: Boolean) {
        lock.withLock {
            val rec = sessions[session] ?: throw violation("setTemplateHistory unknown $session")
            if (rec.freedCount != 0) throw violation("setTemplateHistory freed $session")
        }
    }

    override fun reset(session: Long) {
        lock.withLock {
            val rec = sessions[session] ?: throw violation("reset unknown $session")
            if (rec.freedCount != 0) throw violation("reset freed $session")
            rec.resetCalls++
        }
    }

    override fun metrics(session: Long): String {
        if (session == 0L) return """{"session_active":false}"""
        lock.withLock {
            val rec = sessions[session] ?: throw violation("metrics unknown $session")
            if (rec.freedCount != 0) throw violation("metrics freed $session")
            rec.activeReads++
        }
        try {
            metricsEntered?.countDown()
            metricsGate?.await()
            return """{"session_active":true}"""
        } finally {
            lock.withLock { sessions.getValue(session).activeReads-- }
        }
    }

    fun sessionInfo(handle: Long): SessionRec = lock.withLock { sessions.getValue(handle) }

    fun lastSessionHandle(): Long = lock.withLock { sessions.keys.last() }

    fun lastModelHandle(): Long = lock.withLock { models.keys.last() }
}

private object NoopCallback : NativeEngine.TokenCallback {
    override fun onToken(
        tokenId: Int,
        piece: String,
        ttftNs: Long,
        prefillTokens: Int,
        prefillNs: Long,
        decodeTokens: Int,
        decodeNs: Long,
        position: Int,
    ) = Unit

    override fun onTokenPart(
        tokenId: Int,
        piece: String,
        kind: Int,
        ttftNs: Long,
        prefillTokens: Int,
        prefillNs: Long,
        decodeTokens: Int,
        decodeNs: Long,
        position: Int,
    ) = Unit
}

private class DelayGate {
    val entered = CountDownLatch(1)
    val release = CountDownLatch(1)
}

class SessionManagerTest {
    private fun load(
        manager: SessionManager,
        fake: FakeNativeEngine,
        modelName: String = "model.gguf",
        backend: String = "aarch64",
        contextLen: Int = 128,
        workers: Int = 2,
    ): LoadOutcome.Loaded {
        val outcome = manager.loadModel(
            path = "/models/$modelName",
            modelName = modelName,
            requestedBackend = backend,
            paramsForInfo = { SessionParams(contextLen, workers, backend) },
        )
        assertTrue("expected loaded outcome, got $outcome", outcome is LoadOutcome.Loaded)
        return outcome as LoadOutcome.Loaded
    }

    private fun generate(
        manager: SessionManager,
        modelName: String = "model.gguf",
        backend: String = "aarch64",
        contextLen: Int = 128,
        workers: Int = 2,
        maxTokens: Int = 8,
        callback: NativeEngine.TokenCallback = NoopCallback,
        onChanged: ((SessionInfo) -> Unit)? = null,
    ): GenerationOutcome = manager.generate(
        path = "/models/$modelName",
        modelName = modelName,
        params = SessionParams(contextLen, workers, backend),
        thinking = false,
        templateHistory = false,
        prompt = "hi",
        maxTokens = maxTokens,
        temperature = 0f,
        topK = 0,
        topP = 1f,
        seed = 0L,
        stopAtEos = false,
        callback = callback,
        onSessionChanged = onChanged,
    )

    @Test
    fun rotationAndRecreateKeepTheLoadedSession() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val before = manager.snapshot()
        assertTrue(before.sessionReady)
        assertEquals("model.gguf", before.loadedModelName)
        // A configuration change destroys and recreates the Activity but the
        // ViewModel (and therefore SessionManager) is retained.
        assertEquals(before, manager.snapshot())
        generate(manager)
        assertEquals(1, fake.openModelCalls.size)
        assertEquals(1, fake.createSessionCalls.size)
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun backgroundAndReturnKeepTheSessionUsable() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val first = generate(manager)
        assertEquals("aarch64-neon-dotprod", manager.snapshot().runtimeBackend)
        assertTrue(first.statsJson.contains("aarch64-neon-dotprod"))
        // Stopping/resuming the Activity does not call onCleared; returning
        // reuses the same native session without re-opening the model.
        val second = generate(manager)
        assertTrue(second.statsJson.contains("aarch64-neon-dotprod"))
        assertEquals(1, fake.openModelCalls.size)
        assertEquals(1, fake.createSessionCalls.size)
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun switchModelWhileGeneratingIsRejectedWithoutFreeing() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val entered = CountDownLatch(1)
        fake.armBlockingGenerate(entered)
        var error: Throwable? = null
        val genThread = Thread {
            error = runCatching { generate(manager) }.exceptionOrNull()
        }
        genThread.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        assertTrue(manager.isGenerating())
        val loadRejected = runCatching {
            manager.loadModel(
                path = "/models/other.gguf",
                modelName = "other.gguf",
                requestedBackend = "aarch64",
                paramsForInfo = { SessionParams(128, 2, "aarch64") },
            )
        }.exceptionOrNull()
        assertTrue(loadRejected is IllegalStateException)
        assertTrue(loadRejected!!.message!!.contains("generating"))
        assertEquals(1, fake.openModelCalls.size)
        assertEquals(1, fake.createSessionCalls.size)
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        manager.cancel()
        genThread.join(5000)
        assertNull(error)
        assertEquals("model.gguf", manager.snapshot().loadedModelName)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun switchBackendWhileGeneratingKeepsOldLabelThenRebuildsAfterGeneration() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake, backend = "aarch64")
        val oldSession = fake.lastSessionHandle()
        val oldModel = fake.lastModelHandle()
        val entered = CountDownLatch(1)
        fake.armBlockingGenerate(entered)
        var error: Throwable? = null
        val genThread = Thread {
            error = runCatching { generate(manager, backend = "aarch64") }.exceptionOrNull()
        }
        genThread.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        // Changing settings while generating cannot replace the running
        // session and the active label remains the old backend.
        val rebuildRejected = runCatching {
            manager.rebuildSession("/models/model.gguf", "model.gguf", 128, 2, "scalar")
        }.exceptionOrNull()
        assertTrue(rebuildRejected is IllegalStateException)
        val generateRejected = runCatching { generate(manager, backend = "scalar") }.exceptionOrNull()
        assertTrue(generateRejected is IllegalStateException)
        assertEquals("aarch64-neon-dotprod", manager.snapshot().runtimeBackend)
        assertEquals("aarch64", manager.snapshot().modelBackend)
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        manager.cancel()
        genThread.join(5000)
        assertNull(error)

        var changed: SessionInfo? = null
        val switched = generate(manager, backend = "scalar", onChanged = { changed = it })
        assertNotNull(changed)
        assertEquals("scalar", changed!!.config.backend)
        assertEquals("scalar", changed.runtimeBackend)
        assertEquals("scalar", manager.snapshot().runtimeBackend)
        assertEquals("scalar", manager.snapshot().modelBackend)
        assertTrue(switched.statsJson.contains("\"backend\":\"scalar\""))
        assertEquals(1, fake.sessionInfo(oldSession).freedCount)
        assertEquals(1, fake.models.getValue(oldModel).freedCount)
        assertEquals(1, fake.liveSessionCount())
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun cancelThenStartAgainAtOnceRejectsOverlapAndHasNoStaleCancel() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        fake.armBlockingGenerate(entered, release)
        var firstError: Throwable? = null
        var firstStats: String? = null
        val first = Thread {
            val result = runCatching { generate(manager) }
            firstError = result.exceptionOrNull()
            firstStats = result.getOrNull()?.statsJson
        }
        first.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        manager.cancel()
        // Starting again while the cancelled native call is still unwinding
        // must be refused, not run two generations on one session.
        val overlap = runCatching { generate(manager) }.exceptionOrNull()
        assertTrue(overlap is IllegalStateException)
        assertTrue(overlap!!.message!!.contains("already running"))
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        release.countDown()
        first.join(5000)
        assertNull(firstError)
        assertTrue(firstStats!!.contains("\"cancelled\":true"))

        val second = generate(manager)
        assertFalse(second.statsJson.contains("\"cancelled\":true"))
        assertEquals(1, fake.openModelCalls.size)
        assertEquals(1, fake.createSessionCalls.size)
        assertEquals(0, fake.sessionFreeCalls)
        // A cancel arriving after generation finished cannot poison the next turn.
        manager.cancel()
        val third = generate(manager)
        assertFalse(third.statsJson.contains("\"cancelled\":true"))
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun stopPressedBeforeWorkerEntersGenerateCancelsOnlyThatTurn() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        manager.armGeneration()
        manager.cancel()
        val cancelled = runCatching { generate(manager) }.exceptionOrNull()
        assertTrue(cancelled is GenerationCancelledException)
        assertEquals(0, fake.generateCalls)
        assertEquals(1, fake.createSessionCalls.size)
        assertEquals(0, fake.sessionFreeCalls)
        assertTrue(manager.snapshot().sessionReady)
        val next = generate(manager)
        assertFalse(next.statsJson.contains("\"cancelled\":true"))
        assertEquals(1, fake.generateCalls)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun destroyBeforeGenerationRejectsAndNeverCallsNative() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        manager.destroy()
        val rejected = runCatching { generate(manager) }.exceptionOrNull()
        assertTrue(rejected is IllegalStateException)
        assertEquals(0, fake.generateCalls)
        assertEquals(0, fake.models.values.count { it.freedCount == 0 })
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun destroyWhileLoadingCancelsAndFreesBothHandlesOnce() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val oldModel = fake.lastModelHandle()
        val oldSession = fake.lastSessionHandle()
        val openEntered = CountDownLatch(1)
        val openGate = CountDownLatch(1)
        fake.armBlockingModelOpen(openEntered, openGate)
        var loadError: Throwable? = null
        var loadOutcome: LoadOutcome? = null
        val loadThread = Thread {
            val result = runCatching {
                manager.loadModel(
                    path = "/models/new.gguf",
                    modelName = "new.gguf",
                    requestedBackend = "aarch64",
                    paramsForInfo = { SessionParams(128, 2, "aarch64") },
                )
            }
            loadError = result.exceptionOrNull()
            loadOutcome = result.getOrNull()
        }
        loadThread.start()
        assertTrue(openEntered.await(5, TimeUnit.SECONDS))
        val destroyThread = Thread { manager.destroy() }
        destroyThread.start()
        Thread.sleep(50)
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        openGate.countDown()
        loadThread.join(5000)
        destroyThread.join(5000)
        assertNull(loadError)
        assertEquals(LoadOutcome.Cancelled, loadOutcome)
        assertEquals(1, fake.models.getValue(oldModel).freedCount)
        assertEquals(1, fake.sessionInfo(oldSession).freedCount)
        assertEquals(0, fake.models.values.count { it.freedCount == 0 })
        assertTrue(fake.models.values.all { it.freedCount == 1 })
        // The aborted replacement model was freed exactly once.
        assertEquals(2, fake.openModelCalls.size)
        assertEquals(2, fake.modelFreeCalls)
        assertEquals(1, fake.sessionFreeCalls)
    }

    @Test
    fun destroyWhileGeneratingWaitsForGenerationToEndBeforeFree() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val session = fake.lastSessionHandle()
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        fake.armBlockingGenerate(entered, release)
        var genError: Throwable? = null
        val genThread = Thread {
            genError = runCatching { generate(manager) }.exceptionOrNull()
        }
        genThread.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        var destroyDone = false
        val destroyThread = Thread {
            manager.destroy()
            destroyDone = true
        }
        destroyThread.start()
        Thread.sleep(50)
        assertEquals(0, fake.sessionFreeCalls)
        assertEquals(0, fake.modelFreeCalls)
        assertTrue(fake.sessionInfo(session).cancelCalls > 0)
        release.countDown()
        genThread.join(5000)
        destroyThread.join(5000)
        assertNull(genError)
        assertTrue(destroyDone)
        assertTrue(fake.allHandlesFreedOnce())
        assertEquals(0, fake.liveSessionCount())
    }

    @Test
    fun destroyWhileLoadingWaitingForSessionCreateAbortsReplacement() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        val entered = CountDownLatch(1)
        val gate = CountDownLatch(1)
        fake.armBlockingSessionCreate(entered, gate)
        var outcome: LoadOutcome? = null
        val loadThread = Thread {
            outcome = manager.loadModel(
                path = "/models/a.gguf",
                modelName = "a.gguf",
                requestedBackend = "aarch64",
                paramsForInfo = { SessionParams(128, 2, "aarch64") },
            )
        }
        loadThread.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        val destroyThread = Thread { manager.destroy() }
        destroyThread.start()
        Thread.sleep(50)
        gate.countDown()
        loadThread.join(5000)
        destroyThread.join(5000)
        assertEquals(LoadOutcome.Cancelled, outcome)
        assertEquals(1, fake.openModelCalls.size)
        assertEquals(1, fake.createSessionCalls.size)
        assertEquals(1, fake.modelFreeCalls)
        assertEquals(1, fake.sessionFreeCalls)
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun lowMemoryCallbackLeavesHandlesUntouchedAndSessionUsable() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        manager.onLowMemory()
        assertEquals(0, fake.modelFreeCalls)
        assertEquals(0, fake.sessionFreeCalls)
        assertTrue(manager.snapshot().sessionReady)
        val outcome = generate(manager)
        assertFalse(outcome.statsJson.contains("\"cancelled\":true"))
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun nativeErrorDuringGenerationFreesSessionOnceAndNextTurnRebuilds() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val oldSession = fake.lastSessionHandle()
        val oldModel = fake.lastModelHandle()
        fake.nextGenerateError = RuntimeException("session mutex poisoned")
        val failed = runCatching { generate(manager) }.exceptionOrNull()
        assertTrue(failed is RuntimeException)
        assertTrue(failed!!.message!!.contains("poisoned"))
        assertEquals(1, fake.sessionInfo(oldSession).freedCount)
        assertEquals(0, fake.models.getValue(oldModel).freedCount)
        assertFalse(manager.snapshot().sessionReady)
        assertEquals("model.gguf", manager.snapshot().loadedModelName)
        // The next turn creates a fresh session on the surviving model.
        var changed: SessionInfo? = null
        val next = generate(manager, onChanged = { changed = it })
        assertNotNull(changed)
        assertFalse(next.statsJson.contains("\"cancelled\":true"))
        assertEquals(1, fake.openModelCalls.size)
        assertEquals(2, fake.createSessionCalls.size)
        assertEquals(1, fake.sessionFreeCalls)
        assertEquals(1, fake.liveSessionCount())
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun backendRebuildFailureRetainsPreviousSessionAndReason() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake, backend = "aarch64")
        val oldSession = fake.lastSessionHandle()
        val oldModel = fake.lastModelHandle()
        fake.failingBackends += "ounpu"
        val failed = runCatching {
            manager.rebuildSession("/models/model.gguf", "model.gguf", 128, 2, "ounpu")
        }.exceptionOrNull()
        assertTrue(failed is RuntimeException)
        assertTrue(failed!!.message!!.contains("unknown backend: ounpu"))
        assertEquals(0, fake.sessionInfo(oldSession).freedCount)
        assertEquals(0, fake.models.getValue(oldModel).freedCount)
        assertTrue(manager.snapshot().sessionReady)
        assertEquals("aarch64-neon-dotprod", manager.snapshot().runtimeBackend)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun hundredLoadGenerateCancelFreeCyclesFreeEveryHandleExactlyOnce() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        val cycles = 100
        repeat(cycles) { i ->
            val loaded = load(manager, fake, modelName = "cycle-$i.gguf", backend = if (i % 2 == 0) "aarch64" else "scalar")
            assertTrue(loaded.info.config.modelName == "cycle-$i.gguf")
            val entered = CountDownLatch(1)
            fake.armBlockingGenerate(entered)
            var generationError: Throwable? = null
            val genThread = Thread {
                generationError = runCatching {
                    generate(manager, modelName = "cycle-$i.gguf", backend = if (i % 2 == 0) "aarch64" else "scalar")
                }.exceptionOrNull()
            }
            genThread.start()
            assertTrue(entered.await(5, TimeUnit.SECONDS))
            manager.cancel()
            genThread.join(5000)
            assertNull(generationError)
        }
        assertEquals(cycles, fake.openModelCalls.size)
        assertEquals(cycles, fake.createSessionCalls.size)
        assertEquals(cycles, fake.generateCalls)
        // Each cycle calls manager.cancel() once; that direct call reaches
        // native exactly once per cycle and once per session. While a turn is
        // still active, SessionManager's Stop resender deliberately repeats
        // the cancel (the native call clears its flag when it starts), so
        // count resends separately instead of requiring them to be absent.
        assertEquals(cycles, fake.directCancelCalls)
        assertEquals(fake.cancelCalls, fake.directCancelCalls + fake.resendCancelCalls)
        assertTrue(fake.cancelCalls >= cycles)
        assertTrue(fake.sessions.values.all { it.cancelCalls >= 1 })
        assertTrue(fake.sessions.values.all { it.directCancelCalls == 1 })
        assertEquals(cycles - 1, fake.modelFreeCalls)
        assertEquals(cycles - 1, fake.sessionFreeCalls)
        assertEquals(1, fake.liveSessionCount())
        manager.destroy()
        assertEquals(cycles, fake.modelFreeCalls)
        assertEquals(cycles, fake.sessionFreeCalls)
        assertTrue(fake.allHandlesFreedOnce())
        assertTrue(fake.models.values.all { it.freedCount == 1 })
        assertTrue(fake.sessions.values.all { it.freedCount == 1 })
    }

    @Test
    fun sessionReplacedByGenerateWaitsForRunningTelemetry() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val old = fake.lastSessionHandle()
        val entered = CountDownLatch(1)
        val gate = CountDownLatch(1)
        fake.metricsEntered = entered
        fake.metricsGate = gate
        val reader = Thread { runCatching { manager.metrics() } }
        reader.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        val writer = Thread { runCatching { generate(manager, contextLen = 256) } }
        writer.start()
        Thread.sleep(100)
        assertEquals(0, fake.sessionInfo(old).freedCount)
        gate.countDown()
        reader.join(5000)
        writer.join(5000)
        assertEquals(1, fake.sessionInfo(old).freedCount)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun stopNeverBlocksWhileASessionIsBeingCreated() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val entered = CountDownLatch(1)
        val gate = CountDownLatch(1)
        fake.armBlockingSessionCreate(entered, gate)
        var error: Throwable? = null
        val worker = Thread { error = runCatching { generate(manager, contextLen = 256) }.exceptionOrNull() }
        worker.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        val stop = Thread { manager.cancel() }
        stop.start()
        stop.join(2000)
        val blocked = stop.isAlive
        gate.countDown()
        worker.join(5000)
        assertFalse("Stop blocked the calling thread", blocked)
        assertTrue(error is GenerationCancelledException)
        assertEquals(0, fake.generateCalls)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun stopAtTheInstantGenerationStartsIsNotLost() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        fake.beforeGenerateStarts = { manager.cancel() }
        assertTrue(generate(manager).statsJson.contains("\"cancelled\":true"))
        assertFalse(generate(manager).statsJson.contains("\"cancelled\":true"))
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun stopBeforePrefillEndsItWithoutWaitingForAToken() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        // Blocks in "prefill" with no callbacks; the Stop lands just before
        // the native call clears its flag.
        fake.armBlockingGenerate(CountDownLatch(1))
        fake.beforeGenerateStarts = { manager.cancel() }
        var stats = ""
        val worker = Thread { stats = generate(manager).statsJson }
        worker.isDaemon = true
        worker.start()
        worker.join(5000)
        assertFalse("Stop was lost during prefill", worker.isAlive)
        assertTrue(stats.contains("\"cancelled\":true"))
        // The resender must not reach into the next turn.
        repeat(5) {
            assertFalse(generate(manager).statsJson.contains("\"cancelled\":true"))
            Thread.sleep(20)
        }
        manager.destroy()
        assertTrue(fake.violations.toString(), fake.violations.isEmpty())
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun destroyAtTheInstantGenerationStartsStillEndsIt() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val destroyer = Thread { manager.destroy() }
        // Blocks in "prefill" with no callbacks until a cancel arrives.
        fake.armBlockingGenerate(CountDownLatch(1))
        fake.beforeGenerateStarts = {
            destroyer.start()
            Thread.sleep(20)
        }
        val worker = Thread { runCatching { generate(manager) } }
        worker.start()
        worker.join(5000)
        assertFalse("generation kept running after destroy", worker.isAlive)
        destroyer.join(5000)
        assertFalse(destroyer.isAlive)
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun stopResendDuringActiveTurnIsSeparateAndNeverReachesTheNextTurn() {
        val fake = FakeNativeEngine()
        val gates = List(4) { DelayGate() }
        val delayIndex = AtomicInteger(0)
        val extraGate = CountDownLatch(1)
        val delays = CopyOnWriteArrayList<Long>()
        val manager = SessionManager(
            fake,
            stopResendDelay = { ms ->
                delays += ms
                val index = delayIndex.getAndIncrement()
                if (index < gates.size) {
                    gates[index].entered.countDown()
                    gates[index].release.await()
                } else {
                    extraGate.await()
                }
            },
        )
        load(manager, fake)
        val firstSession = fake.lastSessionHandle()
        val firstEntered = CountDownLatch(1)
        val firstRelease = CountDownLatch(1)
        fake.armBlockingGenerate(firstEntered, firstRelease)
        val firstResend = CountDownLatch(1)
        fake.resendCancelLatch = firstResend
        var firstError: Throwable? = null
        val firstGen = Thread { firstError = runCatching { generate(manager) }.exceptionOrNull() }
        firstGen.start()
        assertTrue(firstEntered.await(5, TimeUnit.SECONDS))
        // Hold the native generation open after the direct cancel so the
        // resender runs against the still-active turn. It must wait the full
        // STOP_RESEND_MS delay before its first resend.
        manager.cancel()
        assertEquals(1, fake.directCancelCalls)
        assertEquals(0, fake.resendCancelCalls)
        assertTrue("resender did not request the first delay", gates[0].entered.await(5, TimeUnit.SECONDS))
        assertEquals(listOf(50L), delays.toList())
        assertFalse(
            "resend was delivered before the 50 ms first-resend delay",
            firstResend.await(25, TimeUnit.MILLISECONDS),
        )
        assertEquals(0, fake.resendCancelCalls)
        assertEquals(1, fake.sessionInfo(firstSession).directCancelCalls)
        assertEquals(0, fake.sessionInfo(firstSession).resendCancelCalls)
        gates[0].release.countDown()
        assertTrue("resend was not delivered while the turn was active", firstResend.await(5, TimeUnit.SECONDS))
        assertTrue("resender did not request the second delay", gates[1].entered.await(5, TimeUnit.SECONDS))
        assertEquals(1, fake.resendCancelCalls)
        assertEquals(1, fake.sessionInfo(firstSession).resendCancelCalls)
        assertEquals(fake.cancelCalls, fake.directCancelCalls + fake.resendCancelCalls)
        firstRelease.countDown()
        firstGen.join(5000)
        assertFalse(firstGen.isAlive)
        assertNull(firstError)
        gates[1].release.countDown()

        // A new turn on a new session must only see its own Stop: the old
        // turn's resender is bounded by its turn id. Load takes the exclusive
        // handle lock, so any in-flight resend for the first session has
        // finished before the second session exists.
        load(manager, fake, modelName = "next.gguf")
        val secondSession = fake.lastSessionHandle()
        assertTrue(secondSession != firstSession)
        val firstSessionCancels = fake.sessionInfo(firstSession).cancelCalls
        val firstSessionResends = fake.sessionInfo(firstSession).resendCancelCalls
        assertEquals(2, firstSessionCancels)
        assertEquals(1, firstSessionResends)
        val secondEntered = CountDownLatch(1)
        val secondRelease = CountDownLatch(1)
        fake.armBlockingGenerate(secondEntered, secondRelease)
        val secondResend = CountDownLatch(1)
        fake.resendCancelLatch = secondResend
        var secondError: Throwable? = null
        val secondGen = Thread {
            secondError = runCatching { generate(manager, modelName = "next.gguf") }.exceptionOrNull()
        }
        secondGen.start()
        assertTrue(secondEntered.await(5, TimeUnit.SECONDS))
        assertEquals(0, fake.sessionInfo(secondSession).cancelCalls)
        manager.cancel()
        assertEquals(2, fake.directCancelCalls)
        assertEquals(1, fake.resendCancelCalls)
        assertEquals(1, fake.sessionInfo(secondSession).directCancelCalls)
        assertEquals(0, fake.sessionInfo(secondSession).resendCancelCalls)
        assertTrue("resender did not request a delay for the second turn", gates[2].entered.await(5, TimeUnit.SECONDS))
        assertFalse(
            "second-turn resend was delivered before the 50 ms first-resend delay",
            secondResend.await(25, TimeUnit.MILLISECONDS),
        )
        assertEquals(0, fake.sessionInfo(secondSession).resendCancelCalls)
        gates[2].release.countDown()
        assertTrue(secondResend.await(5, TimeUnit.SECONDS))
        assertTrue("resender did not request the second delay for the second turn", gates[3].entered.await(5, TimeUnit.SECONDS))
        assertEquals(2, fake.resendCancelCalls)
        assertEquals(1, fake.sessionInfo(secondSession).resendCancelCalls)
        assertEquals(firstSessionCancels, fake.sessionInfo(firstSession).cancelCalls)
        assertEquals(firstSessionResends, fake.sessionInfo(firstSession).resendCancelCalls)
        secondRelease.countDown()
        secondGen.join(5000)
        assertFalse(secondGen.isAlive)
        assertNull(secondError)
        gates[3].release.countDown()
        extraGate.countDown()
        assertTrue("unexpected resend delay", delays.all { it == 50L })
        manager.destroy()
        assertTrue(fake.violations.toString(), fake.violations.isEmpty())
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun staleCancelFromFinishedTurnDoesNotCancelNextTurn() {
        val fake = FakeNativeEngine()
        val cancelCaptured = CountDownLatch(1)
        val releaseCancel = CountDownLatch(1)
        val manager = SessionManager(
            fake,
            afterCancelCapture = {
                cancelCaptured.countDown()
                releaseCancel.await()
            },
        )
        load(manager, fake)
        fake.zeroTokenGeneration = true
        val firstSession = fake.lastSessionHandle()
        val firstEntered = CountDownLatch(1)
        val firstRelease = CountDownLatch(1)
        fake.armBlockingGenerate(firstEntered, firstRelease)
        var firstError: Throwable? = null
        var firstStats: String? = null
        val firstGen = Thread {
            val result = runCatching { generate(manager) }
            firstError = result.exceptionOrNull()
            firstStats = result.getOrNull()?.statsJson
        }
        firstGen.start()
        assertTrue(firstEntered.await(5, TimeUnit.SECONDS))

        var cancelDone = false
        val stop = Thread {
            manager.cancel()
            cancelDone = true
        }
        stop.start()
        assertTrue("cancel() did not capture turn 1", cancelCaptured.await(5, TimeUnit.SECONDS))
        // Turn 1 ends while the old Stop is parked after capturing turn 1.
        firstRelease.countDown()
        firstGen.join(5000)
        assertFalse(firstGen.isAlive)
        assertNull(firstError)
        assertFalse(firstStats!!.contains("\"cancelled\":true"))
        assertFalse(manager.isGenerating())
        fake.zeroTokenGeneration = false

        // Turn 2 starts on a fresh session before the parked Stop resumes.
        load(manager, fake, modelName = "next.gguf")
        val secondSession = fake.lastSessionHandle()
        assertTrue(secondSession != firstSession)
        manager.armGeneration()
        val secondEntered = CountDownLatch(1)
        val secondRelease = CountDownLatch(1)
        fake.armBlockingGenerate(secondEntered, secondRelease)
        var secondError: Throwable? = null
        var secondStats: String? = null
        val secondGen = Thread {
            val result = runCatching { generate(manager, modelName = "next.gguf") }
            secondError = result.exceptionOrNull()
            secondStats = result.getOrNull()?.statsJson
        }
        secondGen.start()
        assertTrue(secondEntered.await(5, TimeUnit.SECONDS))
        assertTrue(manager.isGenerating())

        // Now the stale Stop resumes; it must not touch turn 2's session.
        releaseCancel.countDown()
        stop.join(5000)
        assertTrue("cancel() did not return", cancelDone)
        assertEquals(0, fake.sessionInfo(secondSession).cancelCalls)
        assertEquals(0, fake.sessionInfo(secondSession).directCancelCalls)
        assertEquals(0, fake.sessionInfo(secondSession).resendCancelCalls)
        assertEquals(0, fake.sessionInfo(firstSession).cancelCalls)

        secondRelease.countDown()
        secondGen.join(5000)
        assertFalse(secondGen.isAlive)
        assertNull(secondError)
        assertTrue(secondStats!!.contains("\"cancelled\":false"))
        manager.destroy()
        assertTrue(fake.violations.toString(), fake.violations.isEmpty())
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun cancelDuringDecodeEndsTurnAndNextTurnIsNotCancelled() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        var tokenCallbacks = 0
        val callback = object : NativeEngine.TokenCallback {
            override fun onToken(
                tokenId: Int,
                piece: String,
                ttftNs: Long,
                prefillTokens: Int,
                prefillNs: Long,
                decodeTokens: Int,
                decodeNs: Long,
                position: Int,
            ) {
                tokenCallbacks++
                entered.countDown()
                assertTrue(release.await(5, TimeUnit.SECONDS))
            }

            override fun onTokenPart(
                tokenId: Int,
                piece: String,
                kind: Int,
                ttftNs: Long,
                prefillTokens: Int,
                prefillNs: Long,
                decodeTokens: Int,
                decodeNs: Long,
                position: Int,
            ) = Unit
        }
        var outcome: GenerationOutcome? = null
        var error: Throwable? = null
        val worker = Thread {
            val result = runCatching { generate(manager, callback = callback) }
            error = result.exceptionOrNull()
            outcome = result.getOrNull()
        }
        worker.start()
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        manager.cancel()
        release.countDown()
        worker.join(5000)
        assertFalse(worker.isAlive)
        assertNull(error)
        assertTrue(outcome!!.statsJson.contains("\"cancelled\":true"))
        assertEquals(1, tokenCallbacks)
        assertEquals(1, fake.directCancelCalls)
        assertFalse(generate(manager).statsJson.contains("\"cancelled\":true"))
        manager.destroy()
        assertTrue(fake.violations.toString(), fake.violations.isEmpty())
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun zeroTokenGenerationKeepsSessionUsableAndNotCancelled() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        fake.zeroTokenGeneration = true
        val empty = generate(manager, maxTokens = 0)
        assertTrue(empty.statsJson.contains("\"generated\":0"))
        assertFalse(empty.statsJson.contains("\"cancelled\":true"))
        assertTrue(manager.snapshot().sessionReady)
        fake.zeroTokenGeneration = false
        val next = generate(manager)
        assertTrue(next.statsJson.contains("\"generated\":1"))
        assertFalse(next.statsJson.contains("\"cancelled\":true"))
        assertEquals(1, fake.createSessionCalls.size)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }

    @Test
    fun doubleDestroyFreesEveryHandleOnceAndIsIdempotent() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        generate(manager)
        manager.destroy()
        manager.destroy()
        assertTrue(manager.snapshot().destroyed)
        assertEquals(1, fake.modelFreeCalls)
        assertEquals(1, fake.sessionFreeCalls)
        assertTrue(fake.violations.toString(), fake.violations.isEmpty())
        assertTrue(fake.allHandlesFreedOnce())
        val rejected = runCatching { generate(manager) }.exceptionOrNull()
        assertTrue(rejected is IllegalStateException)
    }

    @Test
    fun ordinaryGenerationErrorKeepsTheConversation() {
        val fake = FakeNativeEngine()
        val manager = SessionManager(fake)
        load(manager, fake)
        fake.nextGenerateError = RuntimeException("invalid top_p: 0")
        assertTrue(runCatching { generate(manager) }.isFailure)
        assertEquals(0, fake.sessionFreeCalls)
        assertTrue(manager.snapshot().sessionReady)
        generate(manager)
        assertEquals(1, fake.createSessionCalls.size)
        manager.destroy()
        assertTrue(fake.allHandlesFreedOnce())
    }
}
