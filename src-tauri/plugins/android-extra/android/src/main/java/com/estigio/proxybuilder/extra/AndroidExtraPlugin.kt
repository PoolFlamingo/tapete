package com.estigio.proxybuilder.extra

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.provider.OpenableColumns
import android.provider.Settings
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.view.WindowManager
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg
class ShareArgs {
    lateinit var path: String
    var kind: String = "*/*"
}

@InvokeArg
class DataArgs {
    lateinit var data: String
}

@InvokeArg
class TextArgs {
    lateinit var text: String
}

@InvokeArg
class ToggleArgs {
    var on: Boolean = false
}

@InvokeArg
class PathArgs {
    lateinit var path: String
}

@InvokeArg
class UriArgs {
    lateinit var uri: String
}

@InvokeArg
class FriendChecksArgs {
    /** The app data folder; without it, they are cancelled. */
    var data: String? = null
}

@InvokeArg
class FriendNoticeArgs {
    lateinit var friend: String
    lateinit var title: String
    lateinit var body: String
}

@InvokeArg
class ListenArgs {
    lateinit var handler: Channel
}

/**
 * The identity vault: AES-GCM with an Android Keystore key that never leaves it. It is used by the
 * plugin (`vaultSeal`, `vaultOpen`) and by the notifications with the app closed
 * (`FriendNotificationsWorker`).
 * 🛑 The value of `KEY_ALIAS` is never changed: with another alias the sealed identity would not open.
 */
internal object Vault {
    private const val KEYSTORE = "AndroidKeyStore"
    const val KEY_ALIAS = "proxy-builder-identidad"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val IV_LENGTH = 12

    /** The AES key of the Android Keystore: created the first time and never leaves it. */
    private fun key(): SecretKey {
        val keyStore = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (keyStore.getKey(KEY_ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    /** Returns the IV (12 bytes) followed by the ciphertext. */
    fun seal(plaintext: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        return cipher.iv + cipher.doFinal(plaintext)
    }

    fun open(sealed: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, sealed, 0, IV_LENGTH))
        return cipher.doFinal(sealed, IV_LENGTH, sealed.size - IV_LENGTH)
    }
}

/**
 * What only Android does. 🛑 Only Rust calls it (the app's `src/android.rs`); the web view has no
 * permissions on this plugin. The files that are shared or installed are in the app cache, which the
 * template's `FileProvider` (`res/xml/file_paths.xml`, `<cache-path>`) already exposes.
 */
@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.CAMERA], alias = "camera"),
    ],
)
class AndroidExtraPlugin(private val activity: Activity) : Plugin(activity) {
    private var multicastLock: WifiManager.MulticastLock? = null
    private var channel: Channel? = null
    private var scanner: CardScanner? = null

    /** The last file that another app has opened with this one and nobody has picked up. */
    private var pending: String? = null

    private fun authority() = "${activity.packageName}.fileprovider"

    private fun uriFor(path: String): Uri =
        FileProvider.getUriForFile(activity, authority(), File(path))

    // ── Sharing ─────────────────────────────────────────────────────────

    @Command
    fun share(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(ShareArgs::class.java)
            val uri = uriFor(args.path)
            val send = Intent(Intent.ACTION_SEND).apply {
                type = args.kind
                putExtra(Intent.EXTRA_STREAM, uri)
                clipData = ClipData.newRawUri(File(args.path).name, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            val chooser = Intent.createChooser(send, null).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(chooser)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not share")
        }
    }

    @Command
    fun shareText(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(TextArgs::class.java)
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_TEXT, args.text)
            }
            val chooser = Intent.createChooser(send, null).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(chooser)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not share")
        }
    }

    // ── The vault ───────────────────────────────────────────────────────

    private fun resolveData(invoke: Invoke, bytes: ByteArray) {
        invoke.resolve(JSObject().apply { put("data", Base64.encodeToString(bytes, Base64.NO_WRAP)) })
    }

    /** Returns the IV (12 bytes) followed by the ciphertext. */
    @Command
    fun vaultSeal(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(DataArgs::class.java)
            resolveData(invoke, Vault.seal(Base64.decode(args.data, Base64.NO_WRAP)))
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not seal")
        }
    }

    @Command
    fun vaultOpen(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(DataArgs::class.java)
            resolveData(invoke, Vault.open(Base64.decode(args.data, Base64.NO_WRAP)))
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not open")
        }
    }

    // ── The window ──────────────────────────────────────────────────────

    @Command
    fun keepScreenOn(invoke: Invoke) {
        val args = invoke.parseArgs(ToggleArgs::class.java)
        activity.runOnUiThread {
            val window = activity.window
            if (args.on) {
                window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            } else {
                window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
            invoke.resolve()
        }
    }

    @Command
    fun fullscreen(invoke: Invoke) {
        val args = invoke.parseArgs(ToggleArgs::class.java)
        activity.runOnUiThread {
            try {
                val window = activity.window
                val controller = WindowCompat.getInsetsController(window, window.decorView)
                if (args.on) {
                    // A swipe from the edge shows them for a moment; "back" or that swipe
                    // brings them back for good.
                    controller.systemBarsBehavior =
                        WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    controller.hide(WindowInsetsCompat.Type.systemBars())
                } else {
                    controller.show(WindowInsetsCompat.Type.systemBars())
                }
                invoke.resolve()
            } catch (ex: Exception) {
                invoke.reject(ex.message ?: "could not change fullscreen")
            }
        }
    }

    // ── Wi-Fi ───────────────────────────────────────────────────────────

    @Command
    fun multicast(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(ToggleArgs::class.java)
            synchronized(this) {
                if (args.on) {
                    if (multicastLock == null) {
                        val wifi = activity.applicationContext
                            .getSystemService(Context.WIFI_SERVICE) as WifiManager
                        // No counter here: Rust counts who is using it (discover, receive)
                        // (`android::multicast`) and only asks to release it with the last one.
                        multicastLock = wifi.createMulticastLock("proxy-builder-multicast").apply {
                            setReferenceCounted(false)
                        }
                    }
                    if (multicastLock?.isHeld != true) multicastLock?.acquire()
                } else if (multicastLock?.isHeld == true) {
                    multicastLock?.release()
                }
            }
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not change the MulticastLock")
        }
    }

    override fun onDestroy() {
        synchronized(this) {
            if (multicastLock?.isHeld == true) multicastLock?.release()
        }
        activity.runOnUiThread { scanner?.close() }
    }

    // ── The "Identify from a photo" camera (`CardScanner`) ────────────

    @Command
    fun scannerOpen(invoke: Invoke) {
        if (getPermissionState("camera") != PermissionState.GRANTED) {
            requestPermissionForAlias("camera", invoke, "onCameraPermission")
            return
        }
        openCamera(invoke)
    }

    @PermissionCallback
    fun onCameraPermission(invoke: Invoke) {
        if (getPermissionState("camera") == PermissionState.GRANTED) {
            openCamera(invoke)
        } else {
            invoke.reject("no-permission")
        }
    }

    private fun openCamera(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                val s = scanner ?: CardScanner(activity, appWebView ?: run {
                    invoke.reject("no-view")
                    return@runOnUiThread
                }).also { scanner = it }
                s.open({ invoke.resolve() }, { reason -> invoke.reject(reason) })
            } catch (ex: Exception) {
                invoke.reject(ex.message ?: "camera")
            }
        }
    }

    @Command
    fun scannerClose(invoke: Invoke) {
        activity.runOnUiThread {
            scanner?.close()
            invoke.resolve()
        }
    }

    @Command
    fun scannerTorch(invoke: Invoke) {
        val args = invoke.parseArgs(ToggleArgs::class.java)
        activity.runOnUiThread {
            val torchOn = scanner?.torch(args.on) ?: false
            invoke.resolve(JSObject().put("torchOn", torchOn))
        }
    }

    // ── Installing an APK ───────────────────────────────────────────────

    @Command
    fun installApk(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(PathArgs::class.java)
            val reply = JSObject()
            if (!activity.packageManager.canRequestPackageInstalls()) {
                // Android asks for the permission in a setting, not in a dialog: the one for this
                // app is opened, and the person comes back and tries again.
                val settings = Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${activity.packageName}"),
                ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                activity.startActivity(settings)
                reply.put("launched", false)
                invoke.resolve(reply)
                return
            }
            val uri = uriFor(args.path)
            val install = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(install)
            reply.put("launched", true)
            invoke.resolve(reply)
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not open the installer")
        }
    }

    // ── The name of a content:// ────────────────────────────────────────

    @Command
    fun uriName(invoke: Invoke) {
        val reply = JSObject()
        try {
            val args = invoke.parseArgs(UriArgs::class.java)
            val uri = Uri.parse(args.uri)
            activity.contentResolver.query(
                uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null,
            )?.use { c ->
                if (c.moveToFirst()) {
                    val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (i >= 0) reply.put("name", c.getString(i))
                }
            }
        } catch (ex: Exception) {
            // No name: Rust makes do with whatever is in the URI.
        }
        invoke.resolve(reply)
    }

    /** The name the person gave the device or, failing that, its brand and model. */
    @Command
    fun deviceName(invoke: Invoke) {
        val reply = JSObject()
        val custom = try {
            Settings.Global.getString(activity.contentResolver, "device_name")
        } catch (ex: Exception) {
            null
        }
        val brand = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }
        val model = if (Build.MODEL.startsWith(brand, ignoreCase = true)) {
            Build.MODEL
        } else {
            "$brand ${Build.MODEL}"
        }
        reply.put("name", custom?.takeIf { it.isNotBlank() } ?: model)
        invoke.resolve(reply)
    }

    // ── Message notifications with the app closed ───────────────────────

    @Command
    fun friendChecks(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(FriendChecksArgs::class.java)
            FriendNotificationsWorker.schedule(activity.applicationContext, args.data)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not schedule the notifications")
        }
    }

    /** A friends notification with the app open (but unfocused): the same as the `Worker`'s. */
    @Command
    fun friendNotification(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(FriendNoticeArgs::class.java)
            FriendNotificationsWorker.notifyFriend(activity.applicationContext, args.friend, args.title, args.body)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: "could not notify")
        }
    }

    // ── Opening a file from another app ─────────────────────────────────

    private fun pickUp(intent: Intent?) {
        if (intent == null || intent.action != Intent.ACTION_VIEW) return
        val data = intent.data ?: return
        // Files only; the `proxybuilder://` links belong to the deep link plugin.
        if (data.scheme != "content") return
        val uri = data.toString()
        val channel = this.channel
        if (channel == null) {
            pending = uri
        } else {
            channel.send(JSObject().put("uri", uri))
        }
    }

    @Command
    fun listenOpened(invoke: Invoke) {
        val args = invoke.parseArgs(ListenArgs::class.java)
        channel = args.handler
        val saved = pending
        pending = null
        if (saved != null) channel?.send(JSObject().put("uri", saved))
        invoke.resolve()
    }

    /** The app's web view: the scanner puts the camera behind it. */
    private var appWebView: android.webkit.WebView? = null

    override fun load(webView: android.webkit.WebView) {
        super.load(webView)
        appWebView = webView
        // When coming back from "Recents" after the process died, Android delivers the intent it
        // was opened with once again: that `.pbdeck` has already been imported.
        val intent = activity.intent
        if (intent != null &&
            (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0
        ) {
            pickUp(intent)
        }
    }

    override fun onNewIntent(intent: Intent) {
        pickUp(intent)
    }
}
