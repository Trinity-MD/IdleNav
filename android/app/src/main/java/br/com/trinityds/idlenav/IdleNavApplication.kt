package br.com.trinityds.idlenav

import android.app.Application
import br.com.trinityds.idlenav.data.ConfigRepository
import br.com.trinityds.idlenav.engine.GeckoEngineManager
import br.com.trinityds.idlenav.extensions.ExtensionCatalogManager

class IdleNavApplication : Application() {
    lateinit var configRepository: ConfigRepository
        private set

    lateinit var geckoManager: GeckoEngineManager
        private set

    lateinit var extensionCatalogManager: ExtensionCatalogManager
        private set

    override fun onCreate() {
        super.onCreate()
        configRepository = ConfigRepository(this)
        geckoManager = GeckoEngineManager(this)
        extensionCatalogManager = ExtensionCatalogManager(this)
    }
}
