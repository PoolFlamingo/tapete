package com.estigio.proxybuilder.extra

import android.content.Context
import androidx.work.WorkerParameters

/**
 * The class name Tapete 4.1 gave WorkManager. WorkManager stores the class name with the queued
 * periodic job, so after an update, and until the app is first opened (which cancels that job and
 * queues [FriendNotificationsWorker]), it still creates the worker by this name. Without this class
 * those notifications would stop. 🛑 Do not rename or remove it while a 4.1 installation may still
 * update; `consumer-rules.pro` keeps it in the release.
 */
class AvisosAmigos(context: Context, params: WorkerParameters) :
    FriendNotificationsWorker(context, params)
