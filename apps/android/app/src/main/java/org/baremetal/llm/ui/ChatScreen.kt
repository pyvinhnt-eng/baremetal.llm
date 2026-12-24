package org.baremetal.llm.ui

import android.Manifest
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import kotlinx.coroutines.launch
import org.baremetal.llm.AppViewModel
import org.baremetal.llm.data.ReplyLanguage
import org.baremetal.llm.data.fmtOpt
import org.baremetal.llm.data.looksEnglish
import org.baremetal.llm.model.AppSettings
import org.baremetal.llm.model.AppUiState
import org.baremetal.llm.model.ChatMessage
import org.baremetal.llm.ocr.OcrEngine
import org.baremetal.llm.voice.VoiceController
import java.io.File
import java.util.Locale

@Composable
private fun ModelPicker(vm: AppViewModel, state: AppUiState, enabled: Boolean) {
    val chat = state.chat
    val palette = LocalBmllmPalette.current
    var expanded by remember { mutableStateOf(false) }
    Box(modifier = Modifier.widthIn(max = 260.dp)) {
        OutlinedButton(
            onClick = { expanded = true },
            enabled = enabled && chat.models.isNotEmpty(),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .semantics { contentDescription = "Selected model: ${chat.selectedModel ?: "none"}. Change model" },
        ) {
            Text(
                chat.selectedModel ?: "No model",
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.weight(1f),
            )
            Text(" ▾", color = palette.primary)
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            chat.models.forEach { model ->
                DropdownMenuItem(
                    text = { Text("${model.name} (${fmtBytes(model.sizeBytes)})") },
                    onClick = {
                        expanded = false
                        vm.selectModel(model.name)
                    },
                )
            }
        }
    }
}

/**
 * Qwen3.5 thinking-mode reasoning: dimmed and italic, open while it is still
 * streaming, collapsed to one line once the answer starts (tap to toggle).
 */
@Composable
private fun ReasoningBlock(text: String, streaming: Boolean) {
    val palette = LocalBmllmPalette.current
    var expanded by remember { mutableStateOf(false) }
    val open = streaming || expanded
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp)
            .clickable(enabled = !streaming) { expanded = !expanded }
            .semantics {
                contentDescription = if (open) "Reasoning, expanded" else "Reasoning, collapsed; tap to expand"
            },
    ) {
        Text(
            when {
                streaming -> "THINKING…"
                open -> "REASONING ▾"
                else -> "REASONING ▸ (${text.length} chars)"
            },
            style = MaterialTheme.typography.labelSmall,
            color = palette.metadata,
        )
        if (open) {
            Text(
                text.trim(),
                style = MaterialTheme.typography.bodySmall,
                color = palette.metadata,
                fontStyle = FontStyle.Italic,
            )
        }
    }
}

@Composable
private fun MessageBubble(message: ChatMessage, streaming: Boolean = false) {
    val palette = LocalBmllmPalette.current
    val isUser = message.role == "user"
    val unsent = message.unsent
    val accent = when {
        unsent -> palette.metadata
        isUser -> palette.amber
        !message.label.isNullOrEmpty() -> palette.amber
        else -> palette.primary
    }
    val header = when {
        unsent -> "YOU · NOT SENT (CANCELLED)"
        isUser -> "YOU"
        streaming -> "ASSISTANT · STREAMING"
        !message.label.isNullOrEmpty() -> "ASSISTANT · ${message.label}"
        else -> "ASSISTANT"
    }
    Surface(
        color = palette.card,
        border = BorderStroke(1.dp, palette.border),
        shape = RoundedCornerShape(3.dp),
        modifier = Modifier
            .fillMaxWidth()
            .semantics(mergeDescendants = false) {
                contentDescription = when {
                    unsent -> "Your message (cancelled during prompt, not sent)"
                    isUser -> "Your message"
                    else -> "Assistant message"
                }
            },
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            Text(
                header,
                style = MaterialTheme.typography.labelSmall,
                color = accent,
                fontWeight = FontWeight.SemiBold,
            )
            Spacer(Modifier.width(4.dp))
            val reasoning = message.reasoning
            if (!reasoning.isNullOrEmpty()) {
                ReasoningBlock(reasoning, streaming = streaming && message.text.isEmpty())
            }
            SelectionContainer {
                Text(
                    if (streaming && message.text.isEmpty()) {
                        if (reasoning.isNullOrEmpty()) "▌" else ""
                    } else {
                        message.text
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = if (unsent) palette.metadata else MaterialTheme.colorScheme.onSurface,
                    textDecoration = if (unsent) TextDecoration.LineThrough else null,
                )
            }
        }
    }
}

@Composable
fun ChatScreen(
    vm: AppViewModel,
    state: AppUiState,
    settings: AppSettings,
    voice: VoiceController,
    modifier: Modifier,
) {
    val chat = state.chat
    val palette = LocalBmllmPalette.current
    val busy = chat.generating || state.bench.running
    var input by rememberSaveable { mutableStateOf("") }
    // The field keeps its own cursor; text set from code (cleared, photo text)
    // puts the cursor at the end, where the question goes.
    var field by remember { mutableStateOf(TextFieldValue(input, TextRange(input.length))) }
    LaunchedEffect(input) {
        if (field.text != input) field = TextFieldValue(input, TextRange(input.length))
    }
    val inputFocus = remember { FocusRequester() }
    var showNewDialog by rememberSaveable { mutableStateOf(false) }
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val streamingItem = chat.generating || chat.streamingText.isNotEmpty()
    val itemCount = chat.messages.size + if (streamingItem) 1 else 0
    var autoFollow by rememberSaveable { mutableStateOf(true) }

    // ---- voice chat: mic -> prompt, reply -> speech, then listen again.
    val context = LocalContext.current
    var voiceTurn by remember { mutableStateOf(false) }

    // ---- reply language: Vietnamese unless chosen otherwise for this conversation.
    var replyLangCode by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingEnglish by rememberSaveable { mutableStateOf<String?>(null) }
    val replyLang = ReplyLanguage.fromCode(replyLangCode) ?: ReplyLanguage.VIETNAMESE
    LaunchedEffect(chat.messages.isEmpty()) {
        if (chat.messages.isEmpty() && !chat.generating) replyLangCode = null
    }
    LaunchedEffect(replyLang) { voice.replyEnglish = replyLang == ReplyLanguage.ENGLISH }
    fun sendWithLanguage(text: String, lang: ReplyLanguage) {
        vm.sendPrompt(text, lang.instructionFor(text))
    }
    /** Typed English with no language chosen yet asks first; speech never asks. */
    fun submit(text: String, fromVoice: Boolean) {
        if (!fromVoice && replyLangCode == null && looksEnglish(text)) {
            pendingEnglish = text
            return
        }
        sendWithLanguage(text, replyLang)
    }
    var wasGenerating by remember { mutableStateOf(chat.generating) }
    fun micGranted() = ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) ==
        PackageManager.PERMISSION_GRANTED
    fun startMic() {
        voice.listenUnavailableReason()?.let {
            voice.error = it
            return
        }
        voice.startListening { heard ->
            if (!vm.state.value.chat.generating) {
                input = ""
                voiceTurn = true
                submit(heard, fromVoice = true)
            }
        }
    }
    val micPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) startMic() else voice.error = "Microphone permission denied."
    }

    // ---- text from a photo (Tesseract, on the phone) -> message field.
    val ocr = remember { OcrEngine(context) }
    DisposableEffect(ocr) { onDispose { ocr.close() } }
    var ocrBusy by remember { mutableStateOf(false) }
    var ocrMenu by remember { mutableStateOf(false) }
    var ocrNote by remember { mutableStateOf<String?>(null) }
    var ocrError by remember { mutableStateOf<String?>(null) }
    // Set before the camera or picker opens: translate the photo's (English)
    // text into Vietnamese instead of asking about it.
    var ocrTranslate by rememberSaveable { mutableStateOf(false) }
    val photoFile = remember { File(context.cacheDir, "ocr/photo.jpg") }
    LaunchedEffect(input.isBlank()) { if (input.isBlank()) ocrNote = null }
    fun readImage(deleteAfter: File?, cleanup: () -> Unit, read: suspend (String) -> String) {
        ocrBusy = true
        ocrNote = null
        ocrError = null
        val translate = ocrTranslate
        val language = if (translate || replyLang == ReplyLanguage.ENGLISH) "eng" else "vie"
        scope.launch {
            try {
                val text = read(language)
                if (text.isBlank()) {
                    ocrError = "No text found in the image. Try a sharper, well-lit photo with the text filling the frame."
                } else if (translate) {
                    val shown = "Dịch sang tiếng Việt:\n\"\"\"\n$text\n\"\"\""
                    val now = vm.state.value
                    if (text.length <= TRANSLATE_MAX_CHARS && !now.chat.generating && !now.bench.running) {
                        // Measured on Qwen3.5 0.8B: this English instruction over the
                        // fenced text gives the most natural Vietnamese, and no
                        // reply-language line is added on top.
                        vm.sendPrompt(
                            shown,
                            modelText = "Translate the following text into Vietnamese. " +
                                "Reply with the translation only.\n\n\"\"\"\n$text\n\"\"\"",
                        )
                        ocrNote = "Translating ${text.length} characters read from the image. " +
                            "A small model: check names, numbers and days against the original."
                    } else {
                        input = shown
                        runCatching { inputFocus.requestFocus() }
                        ocrNote = "Read ${text.length} characters: too long to translate at once with a " +
                            "512-token context. Delete all but a part (about $TRANSLATE_MAX_CHARS characters), then Send."
                    }
                } else {
                    // Qwen3.5 0.8B answers about the text when it is fenced and the
                    // question is labelled after it; given the bare text it tends to
                    // rewrite it instead.
                    val english = language == "eng"
                    val label = if (english) "Text from the image:" else "Văn bản trong ảnh:"
                    val ask = if (english) "Question: " else "Câu hỏi: "
                    input = "$label\n\"\"\"\n$text\n\"\"\"\n\n$ask" + input.trim()
                    runCatching { inputFocus.requestFocus() }
                    ocrNote = "Read ${text.length} characters. Fix any misread words, type your question after " +
                        "\"${ask.trim()}\", then Send." +
                        if (text.length > 900) " Long text may not fit the model's context; keep only the part you need." else ""
                }
            } catch (e: Exception) {
                ocrError = "Could not read the image: ${e.message ?: e.javaClass.simpleName}"
            } catch (e: OutOfMemoryError) {
                ocrError = "Not enough memory to read this image."
            } finally {
                deleteAfter?.delete()
                cleanup()
                ocrBusy = false
            }
        }
    }
    fun runOcr(uri: Uri, deleteAfter: File?) =
        readImage(deleteAfter, cleanup = {}) { language: String -> ocr.recognize(uri, language) }
    fun runOcrBitmap(bitmap: android.graphics.Bitmap) =
        readImage(null, cleanup = { bitmap.recycle() }) { language: String -> ocr.recognize(bitmap, language) }
    val takePhoto = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { saved ->
        if (saved && photoFile.length() > 0) runOcr(Uri.fromFile(photoFile), deleteAfter = photoFile)
        else photoFile.delete()
    }
    val pickImage = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) runOcr(uri, deleteAfter = null)
    }
    // The in-app camera (framing guide, tap to focus, review before use); the
    // camera app is the fallback when CAMERA is refused.
    var showCamera by remember { mutableStateOf(false) }
    fun startCameraApp() {
        photoFile.parentFile?.mkdirs()
        photoFile.delete()
        val uri = FileProvider.getUriForFile(context, context.packageName + ".ocr", photoFile)
        try {
            takePhoto.launch(uri)
        } catch (e: android.content.ActivityNotFoundException) {
            ocrError = "No camera app found. Use Choose image instead."
        }
    }
    val cameraPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) showCamera = true else startCameraApp()
    }
    fun startCamera() {
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            showCamera = true
        } else {
            cameraPermission.launch(Manifest.permission.CAMERA)
        }
    }
    if (showCamera) {
        OcrCameraDialog(
            onCancel = { showCamera = false },
            onPicture = { bitmap ->
                showCamera = false
                runOcrBitmap(bitmap)
            },
        )
    }
    LaunchedEffect(chat.generating) {
        if (chat.generating && !wasGenerating) voice.beginReply()
        if (!chat.generating && wasGenerating) {
            val last = chat.messages.lastOrNull()
            val replied = last?.role == "assistant" && !chat.cancelled
            if (replied) voice.onReplyText(last!!.text, final = true)
            if (voiceTurn) {
                voiceTurn = false
                if (replied && voice.speakReplies && voice.ttsReady) {
                    voice.whenSpeechDone { if (micGranted()) startMic() }
                }
            }
        }
        wasGenerating = chat.generating
    }
    LaunchedEffect(chat.streamingText) {
        if (chat.generating) voice.onReplyText(chat.streamingText, final = false)
    }

    val isAtBottom by remember {
        derivedStateOf {
            val info = listState.layoutInfo
            val total = info.totalItemsCount
            if (total == 0) {
                true
            } else {
                val last = info.visibleItemsInfo.lastOrNull()
                last != null && last.index == total - 1 &&
                    last.offset + last.size <= info.viewportEndOffset + 24
            }
        }
    }

    // Follow new output only when the user is already at the bottom. User
    // drags end a scroll; if they ended away from the bottom, auto-follow is
    // disabled until they return to the bottom or press "Jump to latest".
    LaunchedEffect(listState.isScrollInProgress) {
        if (!listState.isScrollInProgress) {
            autoFollow = isAtBottom || itemCount == 0
        }
    }
    LaunchedEffect(itemCount, chat.streamingText.length, chat.streamingReasoning.length) {
        if (autoFollow && itemCount > 0) {
            listState.scrollToItem(itemCount - 1, 1_000_000)
        }
    }

    val backendLabel = when {
        chat.sessionReady && chat.activeBackend.isNotEmpty() -> chat.activeBackend
        chat.sessionRebuildNeeded -> "${chat.activeBackend.ifEmpty { settings.backend }} (rebuild pending)"
        else -> settings.backend
    }
    val workersLabel = if (chat.sessionReady) chat.activeWorkers.toString() else settings.workers.toString()
    val contextLimit = if (chat.contextLimit > 0) chat.contextLimit else settings.contextLen

    Column(modifier = modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ModelPicker(vm, state, enabled = !busy && !chat.loadingModel)
            Spacer(Modifier.weight(1f))
            ImportModelButton(vm, enabled = !busy && !chat.loadingModel)
        }
        Spacer(Modifier.width(2.dp))
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
        ) {
            StatusBadge("BACKEND $backendLabel", palette.primary)
            StatusBadge("WORKERS $workersLabel", palette.metadata)
            chat.modelInfo?.let { info ->
                StatusBadge(info.quantization.uppercase(Locale.US), palette.primary)
            }
        }
        if (chat.loadingModel) {
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                color = palette.primary,
                trackColor = palette.border,
            )
            Text(
                "Loading model into memory…",
                style = MaterialTheme.typography.bodySmall,
                color = palette.metadata,
            )
        }
        chat.modelInfo?.let { info ->
            Text(
                "${info.quantization} · ${info.nLayers}L · ${info.dim}d · max ctx ${info.maxSeqLen} · template ${info.chatTemplate} · weights ${fmtBytes(info.weightBytes)}",
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.width(4.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "Context ${chat.contextUsed} / $contextLimit tokens",
                style = MaterialTheme.typography.labelMedium,
                color = if (chat.contextUsed >= contextLimit && contextLimit > 0) palette.amber else palette.metadata,
                modifier = Modifier.weight(1f),
            )
            Text(
                if (contextLimit > 0) "${(chat.contextUsed * 100 / contextLimit).coerceIn(0, 100)}%" else "N/A",
                style = MaterialTheme.typography.labelMedium,
                color = palette.metadata,
            )
        }
        ContextUsageBar(
            used = chat.contextUsed,
            limit = contextLimit,
            modifier = Modifier.padding(top = 2.dp),
        )
        Spacer(Modifier.width(4.dp))
        Text(
            "Prefill ${if (chat.prefillTokS > 0.0) fmtSpeed(chat.prefillTokS) else "N/A"} tok/s · " +
                "Decode ${if (chat.decodeTokS > 0.0) fmtSpeed(chat.decodeTokS) else "N/A"} tok/s · " +
                "TTFT ${if (chat.ttftMs > 0.0) fmtSpeed(chat.ttftMs) else "N/A"} ms · generated ${chat.generated}",
            style = MaterialTheme.typography.labelSmall,
            color = palette.metadata,
            modifier = Modifier.padding(top = 4.dp),
        )
        Text(
            "ITL p50 ${fmtOpt(chat.itlP50Ms)} ms · p95 ${fmtOpt(chat.itlP95Ms)} ms · " +
                "KV ${fmtBytes(chat.kvCacheBytes)} · scratch ${fmtBytes(chat.scratchBytes)}",
            style = MaterialTheme.typography.labelSmall,
            color = palette.metadata,
        )
        if (chat.sessionRebuildNeeded) {
            WarningBanner(
                "Session rebuild needed: context, workers or backend changed. The next prompt rebuilds the KV cache; conversation history is kept.",
                actionLabel = "Rebuild now",
                onAction = vm::rebuildSessionNow,
            )
        }
        if (chat.cancelled || chat.cancelOutcome != null) {
            val message = when (chat.cancelOutcome) {
                "committed_partial" ->
                    "[cancelled — kept partial reply, ${chat.cancelAssistantTokens} tokens committed]"
                "rolled_back" -> "[cancelled during prompt — not sent]"
                else -> "Generation stopped by user (cancelled)."
            }
            Text(
                message,
                style = MaterialTheme.typography.bodySmall,
                color = palette.amber,
                modifier = Modifier.padding(top = 2.dp),
            )
        }
        if (chat.historyReset) {
            WarningBanner(
                "Conversation reset: this model cannot undo a stopped turn, so earlier messages are no longer in its memory.",
            )
        }
        if (chat.contextExhausted) {
            WarningBanner(
                "Context full: start a new conversation or raise the context length in Settings before continuing.",
            )
        }
        chat.error?.let { error ->
            ErrorBanner(error, onDismiss = vm::dismissChatError)
        }
        voice.error?.let { error ->
            ErrorBanner(error, onDismiss = { voice.error = null })
        }
        ocrError?.let { error ->
            ErrorBanner(error, onDismiss = { ocrError = null })
        }
        if (ocrBusy) {
            Text(
                "Reading text from the image…",
                style = MaterialTheme.typography.labelMedium,
                modifier = Modifier.padding(vertical = 2.dp),
            )
            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
        }
        ocrNote?.let { note ->
            Text(
                note,
                style = MaterialTheme.typography.labelMedium,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { ocrNote = null }
                    .padding(vertical = 2.dp),
            )
        }
        Box(modifier = Modifier.weight(1f).fillMaxWidth().padding(vertical = 4.dp)) {
            if (chat.messages.isEmpty() && !streamingItem && !chat.loadingModel) {
                Column(
                    modifier = Modifier.align(Alignment.Center).padding(20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (chat.models.isEmpty()) {
                        Text("No model imported yet.", style = MaterialTheme.typography.titleMedium)
                        ImportModelButton(vm, enabled = !busy)
                        Text(
                            "Import a GGUF file with the system file picker. It is copied into app-private storage; the app requests no storage or INTERNET permissions.",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.metadata,
                        )
                    } else if (!chat.loadingModel && chat.modelInfo == null) {
                        Text(
                            "No model loaded.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.metadata,
                        )
                    } else if (chat.modelInfo != null) {
                        Text(
                            "Ready. Type a prompt below or tap Mic to speak; inference runs on a background thread and streams tokens here.",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.metadata,
                        )
                    }
                }
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .fillMaxSize()
                        .semantics { contentDescription = "Conversation, ${chat.messages.size} messages" },
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(chat.messages) { message -> MessageBubble(message) }
                    if (streamingItem) {
                        item(key = "streaming") {
                            MessageBubble(
                                ChatMessage(
                                    "assistant",
                                    chat.streamingText,
                                    reasoning = chat.streamingReasoning.ifEmpty { null },
                                ),
                                streaming = true,
                            )
                        }
                    }
                }
            }
            if (!autoFollow && itemCount > 0) {
                OutlinedButton(
                    onClick = {
                        scope.launch {
                            listState.scrollToItem(itemCount - 1, 1_000_000)
                            autoFollow = true
                        }
                    },
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(4.dp)
                        .semantics { contentDescription = "Jump to latest message" },
                ) { Text("Jump to latest", style = MaterialTheme.typography.labelSmall) }
            }
        }
        Row(verticalAlignment = Alignment.Bottom) {
            OutlinedTextField(
                value = if (voice.listening) TextFieldValue(voice.partial, TextRange(voice.partial.length)) else field,
                onValueChange = {
                    if (!voice.listening) {
                        field = it
                        input = it.text
                    }
                },
                modifier = Modifier
                    .weight(1f)
                    .focusRequester(inputFocus)
                    .semantics { contentDescription = "Message input" },
                enabled = !chat.loadingModel,
                placeholder = { Text(if (voice.listening) "Listening…" else "Message…") },
                textStyle = MaterialTheme.typography.bodyMedium,
                maxLines = 5,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                keyboardActions = KeyboardActions(
                    onSend = {
                        if (input.isNotBlank() && !chat.generating && chat.selectedModel != null &&
                            !state.bench.running
                        ) {
                            val text = input
                            input = ""
                            submit(text, fromVoice = false)
                        }
                    },
                ),
            )
            Spacer(Modifier.width(6.dp))
            Box {
                OutlinedButton(
                    onClick = { ocrMenu = true },
                    enabled = !ocrBusy && !voice.listening && !chat.generating && !state.bench.running,
                    contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                    modifier = Modifier.semantics { contentDescription = "Read text from a photo" },
                ) { Text("Ảnh") }
                DropdownMenu(expanded = ocrMenu, onDismissRequest = { ocrMenu = false }) {
                    DropdownMenuItem(
                        text = { Text("Chụp ảnh") },
                        onClick = {
                            ocrMenu = false
                            ocrTranslate = false
                            startCamera()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Chọn ảnh") },
                        onClick = {
                            ocrMenu = false
                            ocrTranslate = false
                            pickImage.launch("image/*")
                        },
                    )
                    HorizontalDivider()
                    DropdownMenuItem(
                        text = { Text("Chụp và dịch") },
                        onClick = {
                            ocrMenu = false
                            ocrTranslate = true
                            startCamera()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Chọn và dịch") },
                        onClick = {
                            ocrMenu = false
                            ocrTranslate = true
                            pickImage.launch("image/*")
                        },
                    )
                }
            }
            Spacer(Modifier.width(6.dp))
            OutlinedButton(
                onClick = {
                    when {
                        voice.listening -> voice.stopListening()
                        micGranted() -> startMic()
                        else -> micPermission.launch(Manifest.permission.RECORD_AUDIO)
                    }
                },
                enabled = voice.listening || (
                    !chat.generating && chat.selectedModel != null && !chat.loadingModel && !state.bench.running
                    ),
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                modifier = Modifier.semantics {
                    contentDescription = if (voice.listening) "Stop listening" else "Speak a message"
                },
            ) { Text(if (voice.listening) "Done" else "Mic") }
            Spacer(Modifier.width(6.dp))
            if (chat.generating) {
                Button(
                    onClick = {
                        voiceTurn = false
                        voice.stopSpeaking()
                        vm.stopGeneration()
                    },
                    modifier = Modifier
                        .widthIn(min = 72.dp)
                        .semantics { contentDescription = "Stop generating" },
                ) { Text("Stop") }
            } else {
                Button(
                    onClick = {
                        if (input.isNotBlank()) {
                            val text = input
                            input = ""
                            submit(text, fromVoice = false)
                        }
                    },
                    enabled = input.isNotBlank() && chat.selectedModel != null &&
                        !chat.loadingModel && !state.bench.running,
                    modifier = Modifier
                        .widthIn(min = 72.dp)
                        .semantics { contentDescription = "Send message" },
                ) { Text("Send") }
            }
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
        ) {
            Text(
                "temp ${String.format(Locale.US, "%.2f", settings.temperature)} · top-k ${settings.topK} · " +
                    "top-p ${String.format(Locale.US, "%.2f", settings.topP)} · max new ${settings.maxNewTokens}",
                style = MaterialTheme.typography.labelSmall,
                color = palette.metadata,
                modifier = Modifier.weight(1f),
                maxLines = 2,
            )
            OutlinedButton(
                onClick = {
                    replyLangCode = if (replyLang == ReplyLanguage.ENGLISH) {
                        ReplyLanguage.VIETNAMESE.code
                    } else {
                        ReplyLanguage.ENGLISH.code
                    }
                },
                enabled = !chat.generating,
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 8.dp, vertical = 6.dp),
                modifier = Modifier.semantics {
                    contentDescription = "Reply language ${replyLang.label}; tap to switch"
                },
            ) { Text(replyLang.code.uppercase(Locale.US), style = MaterialTheme.typography.labelMedium) }
            Spacer(Modifier.width(6.dp))
            OutlinedButton(
                onClick = {
                    if (voice.speaking) voice.stopSpeaking() else voice.speakReplies = !voice.speakReplies
                },
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                modifier = Modifier.semantics {
                    contentDescription = when {
                        voice.speaking -> "Stop reading the reply aloud"
                        voice.speakReplies -> "Reading replies aloud is on; tap to turn off"
                        else -> "Reading replies aloud is off; tap to turn on"
                    }
                },
            ) {
                Text(
                    when {
                        voice.speaking -> "Stop voice"
                        voice.speakReplies -> "Voice on"
                        else -> "Voice off"
                    },
                    style = MaterialTheme.typography.labelMedium,
                )
            }
            Spacer(Modifier.width(6.dp))
            OutlinedButton(
                onClick = { showNewDialog = true },
                enabled = !chat.generating && !state.bench.running,
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                modifier = Modifier.semantics { contentDescription = "New conversation" },
            ) { Text("New conversation", style = MaterialTheme.typography.labelMedium) }
        }
    }
    pendingEnglish?.let { text ->
        fun choose(lang: ReplyLanguage) {
            pendingEnglish = null
            replyLangCode = lang.code
            sendWithLanguage(text, lang)
        }
        AlertDialog(
            onDismissRequest = {
                pendingEnglish = null
                input = text
            },
            title = { Text("Ngôn ngữ trả lời", style = MaterialTheme.typography.titleLarge) },
            text = {
                Text(
                    "Bạn vừa viết bằng tiếng Anh. Qwen nên trả lời bằng tiếng Anh hay tiếng Việt? " +
                        "Lựa chọn được giữ cho cả cuộc trò chuyện; đổi lại bằng nút VI/EN.",
                    style = MaterialTheme.typography.bodyMedium,
                )
            },
            confirmButton = {
                TextButton(onClick = { choose(ReplyLanguage.ENGLISH) }) { Text("English") }
            },
            dismissButton = {
                TextButton(onClick = { choose(ReplyLanguage.VIETNAMESE) }) { Text("Tiếng Việt") }
            },
        )
    }
    if (showNewDialog) {
        AlertDialog(
            onDismissRequest = { showNewDialog = false },
            title = { Text("New conversation?", style = MaterialTheme.typography.titleLarge) },
            text = {
                Text(
                    "This clears all messages and resets the KV cache. The input history cannot be restored.",
                    style = MaterialTheme.typography.bodyMedium,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showNewDialog = false
                        vm.resetChat()
                    },
                    modifier = Modifier.semantics { contentDescription = "Confirm new conversation" },
                ) { Text("Start new") }
            },
            dismissButton = {
                TextButton(onClick = { showNewDialog = false }) { Text("Cancel") }
            },
        )
    }
}

/** Longest photo text sent for translation in one go; longer text would overflow the 512-token context. */
private const val TRANSLATE_MAX_CHARS = 600
