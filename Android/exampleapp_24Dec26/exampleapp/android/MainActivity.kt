package dev.dioxus.main

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.webkit.JavascriptInterface
import android.webkit.WebView
import org.json.JSONArray
import java.nio.ByteBuffer
import kotlin.concurrent.thread

typealias BuildConfig = com.example.exampleapp.BuildConfig

class MainActivity : WryActivity() {
    @Volatile private var pending = ""
    @Volatile private var outgoing = ""

    override fun onCreate(state: Bundle?) { super.onCreate(state); if (state == null) handle(intent) }
    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); handle(intent) }
    override fun onWebViewCreate(webView: WebView) { webView.addJavascriptInterface(Bridge(), "Android") }

    @Suppress("DEPRECATION")
    private fun handle(i: Intent) {
        val uri = i.data ?: i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM) ?: return
        if (uri.scheme == "content") load(uri)
    }

    private fun load(uri: Uri) = thread {
        pending = try {
            val bytes = contentResolver.openInputStream(uri)!!.use { input ->
                val out = java.io.ByteArrayOutputStream()
                val chunk = ByteArray(8192)
                while (true) {
                    val n = input.read(chunk)
                    if (n < 0) break
                    out.write(chunk, 0, n)
                    require(out.size() <= 1 shl 20) { "File is over 1 MB" }
                }
                out.toByteArray()
            }
            require(!bytes.contains(0)) { "Not a text file" }
            val text = Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString()
            var name = "file.txt"
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) name = it.getString(0) ?: name
            }
            JSONArray(listOf(uri.toString(), name, text)).toString()
        } catch (e: Exception) {
            JSONArray(listOf("!", "Couldn't open: ${e.message ?: "not UTF-8 text"}", "")).toString()
        }
    }

    private fun write(uri: Uri, text: String) = try {
        contentResolver.openOutputStream(uri, "wt")!!.use { it.write(text.toByteArray()) }
        true
    } catch (e: Exception) { false }

    private fun ask(action: String, code: Int, name: String?) = runOnUiThread {
        val i = Intent(action).addCategory(Intent.CATEGORY_OPENABLE).setType(if (name == null) "*/*" else "application/octet-stream")
        if (name != null) i.putExtra(Intent.EXTRA_TITLE, name)
        try { startActivityForResult(i, code) } catch (e: Exception) {
            pending = JSONArray(listOf("!", "No file picker on this device", "")).toString()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        super.onActivityResult(code, result, data)
        val uri = data?.data ?: return
        if (result != RESULT_OK) return
        try { contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION) } catch (_: SecurityException) {}
        if (code == 2 && !write(uri, outgoing)) return
        load(uri)
    }

    inner class Bridge {
        private val prefs get() = getSharedPreferences("app", Context.MODE_PRIVATE)
        @JavascriptInterface fun take() = pending.also { if (it.isNotEmpty()) pending = "" }
        @JavascriptInterface fun save(uri: String, text: String) = write(Uri.parse(uri), text)
        @JavascriptInterface fun put(k: String, v: String) = prefs.edit().putString(k, v).apply()
        @JavascriptInterface fun get(k: String) = prefs.getString(k, "") ?: ""
        @JavascriptInterface fun pick() { ask(Intent.ACTION_OPEN_DOCUMENT, 1, null) }
        @JavascriptInterface fun saveAs(name: String, text: String) { outgoing = text; ask(Intent.ACTION_CREATE_DOCUMENT, 2, name) }
    }
}
