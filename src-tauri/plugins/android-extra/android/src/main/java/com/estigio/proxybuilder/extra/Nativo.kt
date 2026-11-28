package com.estigio.proxybuilder.extra

/**
 * The Rust part of the app (`libproxy_builder_lib.so`). 🛑 The names of the class and of each
 * method are implemented by Rust through JNI (`Java_com_estigio_proxybuilder_extra_Nativo_<method>`):
 * they are not changed (`consumer-rules.pro` keeps them in the release).
 */
object Nativo {
    /** The notifications to show, as JSON (`[{ amigo, titulo, cuerpo }]`), or `null` (`friends/background.rs`). */
    @JvmStatic
    external fun comprobar(dataDir: String, key: ByteArray): String?

    /** Does Rust want a scanner frame now? (`recognize/live.rs`) */
    @JvmStatic
    external fun quiere(): Boolean

    /**
     * A scanner frame: contiguous RGBA (no padding between rows) and the degrees it has to be
     * rotated, clockwise, to end up upright. `true` if Rust took it.
     */
    @JvmStatic
    external fun fotograma(rgba: ByteArray, width: Int, height: Int, rotation: Int): Boolean
}
