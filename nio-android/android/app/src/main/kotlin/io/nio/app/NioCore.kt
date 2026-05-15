package io.nio.app

object NioCore {
    init {
        System.loadLibrary("nioc")
    }

    external fun startRelay(storagePath: String)
    external fun stopRelay()
    external fun getOtp(): String
}
