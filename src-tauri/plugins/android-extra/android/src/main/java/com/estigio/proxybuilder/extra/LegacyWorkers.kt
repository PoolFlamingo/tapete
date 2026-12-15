package com.estigio.proxybuilder.extra

import android.content.Context
import androidx.work.WorkerParameters
import com.estigio.tapete.extra.FriendNotificationsWorker as CurrentWorker

/**
 * The class names earlier versions gave WorkManager. WorkManager stores the class name with the
 * queued periodic job, so after an update, and until the app is first opened (which cancels that job
 * and queues the current [CurrentWorker]), it still creates the worker by this name. Without these
 * classes those notifications would stop. 🛑 Do not rename, move or remove them while one of those
 * installations may still update; `consumer-rules.pro` keeps them in the release.
 */

/** Tapete 4.1. */
class AvisosAmigos(context: Context, params: WorkerParameters) : CurrentWorker(context, params)

/** Tapete 4.2. */
class FriendNotificationsWorker(context: Context, params: WorkerParameters) :
    CurrentWorker(context, params)
