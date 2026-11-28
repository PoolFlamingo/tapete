package com.estigio.proxybuilder.extra

import android.app.Activity
import android.graphics.Color
import android.graphics.drawable.Drawable
import android.util.Size
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleOwner
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * **The "Identify from a photo" camera**: the fullscreen preview BEHIND the web view (which becomes
 * transparent: the scanner's interface is the React one) and the frames for Rust through JNI
 * (`NativeBridge.deliverFrame`), only when Rust wants them (`NativeBridge.wantsFrame`) and at most one every
 * `INTERVAL_MS`. The heavy work (finding the card, reading it) belongs to Rust
 * (`recognize/live.rs`).
 *
 * Like the `windowed` mode of the QR scanner (`tauri-plugin-barcode-scanner`), with the same version
 * of CameraX. CameraX is tied to the activity lifecycle: in the background it stops by itself.
 */
class CardScanner(private val activity: Activity, private val webView: WebView) {
    private var previewView: PreviewView? = null
    private var provider: ProcessCameraProvider? = null
    private var camera: Camera? = null
    private var savedBackground: Drawable? = null
    private var backgroundReplaced = false
    private var worker: ExecutorService? = null
    private var lastFrameAt = 0L
    private var buffer: ByteArray? = null

    val isOpen: Boolean
        get() = previewView != null

    /** Opens the camera; `onFail` gets the reason if it could not. From the UI thread. */
    fun open(onOpen: () -> Unit, onFail: (String) -> Unit) {
        if (previewView != null) {
            onOpen()
            return
        }
        val view = PreviewView(activity).apply {
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            scaleType = PreviewView.ScaleType.FILL_CENTER
        }
        val parent = webView.parent as? ViewGroup
        if (parent == null) {
            onFail("no-view")
            return
        }
        parent.addView(view, 0)
        webView.bringToFront()
        savedBackground = webView.background
        backgroundReplaced = true
        webView.setBackgroundColor(Color.TRANSPARENT)
        previewView = view
        worker = Executors.newSingleThreadExecutor()

        val future = ProcessCameraProvider.getInstance(activity)
        future.addListener({
            try {
                val p = future.get()
                provider = p
                bind(p, view)
                onOpen()
            } catch (ex: Exception) {
                close()
                onFail(ex.message ?: "camera")
            }
        }, ContextCompat.getMainExecutor(activity))
    }

    private fun bind(p: ProcessCameraProvider, view: PreviewView) {
        val selector = CameraSelector.DEFAULT_BACK_CAMERA
        if (!p.hasCamera(selector)) throw IllegalStateException("no-camera")
        val preview = Preview.Builder().build().also {
            it.setSurfaceProvider(view.surfaceProvider)
        }
        val resolution = ResolutionSelector.Builder()
            .setResolutionStrategy(
                ResolutionStrategy(
                    Size(1280, 720),
                    ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
                ),
            )
            .build()
        val analysis = ImageAnalysis.Builder()
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
            .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
            .setResolutionSelector(resolution)
            .build()
        val analysisExecutor = worker ?: return
        analysis.setAnalyzer(analysisExecutor) { image -> analyze(image) }
        p.unbindAll()
        camera = p.bindToLifecycle(activity as LifecycleOwner, selector, preview, analysis)
    }

    /** Copies the frame (removing the padding of each row) and gives it to Rust if it wants it. */
    private fun analyze(image: ImageProxy) {
        try {
            val now = System.currentTimeMillis()
            if (now - lastFrameAt < INTERVAL_MS || !NativeBridge.wantsFrame()) return
            val plane = image.planes[0]
            val width = image.width
            val height = image.height
            val rowBytes = width * 4
            val size = rowBytes * height
            val data = buffer?.takeIf { it.size == size } ?: ByteArray(size).also { buffer = it }
            val source = plane.buffer
            source.rewind()
            if (plane.rowStride == rowBytes) {
                source.get(data, 0, size)
            } else {
                for (y in 0 until height) {
                    source.position(y * plane.rowStride)
                    source.get(data, y * rowBytes, rowBytes)
                }
            }
            if (NativeBridge.deliverFrame(data, width, height, image.imageInfo.rotationDegrees)) lastFrameAt = now
        } catch (_: Throwable) {
            // A frame that fails is dropped: another one will come.
        } finally {
            image.close()
        }
    }

    /** Turns the torch on or off; `false` if there is no flash. */
    fun torch(on: Boolean): Boolean {
        val c = camera ?: return false
        if (!c.cameraInfo.hasFlashUnit()) return false
        c.cameraControl.enableTorch(on)
        return on
    }

    /** Closes the camera and gives the web view its background back. From the UI thread. */
    fun close() {
        provider?.unbindAll()
        provider = null
        camera = null
        previewView?.let { (it.parent as? ViewGroup)?.removeView(it) }
        previewView = null
        // The previous background, exactly as it was (also if it had none).
        if (backgroundReplaced) webView.background = savedBackground
        backgroundReplaced = false
        savedBackground = null
        worker?.shutdown()
        worker = null
        buffer = null
    }

    companion object {
        /** The least time between two frames for Rust (about 8 per second at most). */
        const val INTERVAL_MS = 120L
    }
}
