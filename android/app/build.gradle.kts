import groovy.json.JsonOutput
import groovy.json.JsonSlurper
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val syncSharedWebAssets by tasks.registering {
    val repoRoot = rootProject.projectDir.parentFile
    val extSrcDir = file("${repoRoot}/extensions/blockidle-estado-extensao/v2")
    val extDestDir = file("src/main/assets/extensions/blockidle-estado-extensao")
    val panelSrcHtml = file("${repoRoot}/src/blockidle_panel.html")
    val panelDestDir = file("src/main/assets/panel")

    inputs.dir(extSrcDir)
    inputs.file(panelSrcHtml)
    outputs.dir(extDestDir)
    outputs.dir(panelDestDir)

    doLast {
        if (extSrcDir.isDirectory) {
            extDestDir.mkdirs()
            val catalogSrc = File(extSrcDir, "catalog_fallback.js")
            if (catalogSrc.isFile) {
                catalogSrc.copyTo(File(extDestDir, "catalog_fallback.js"), overwrite = true)
            }
            val contentSrc = File(extSrcDir, "content.js")
            if (contentSrc.isFile) {
                var js = contentSrc.readText(Charsets.UTF_8)
                // Make standalone drawer mobile-friendly on narrow viewports and default collapsed on mobile
                js = js.replace(
                    "panelOpen: true,",
                    "panelOpen: (typeof window !== 'undefined' ? window.innerWidth > 760 : false),"
                )
                js = js.replace(
                    "#bi-hud-panel.bi-hidden { display: none; }",
                    "#bi-hud-panel.bi-hidden { display: none !important; }\n" +
                        "    @media (max-width: 760px) { #bi-hud-panel { width: 88vw !important; max-width: 340px; height: 62vh !important; position: fixed !important; bottom: 0; right: 0; top: auto !important; border-radius: 12px 0 0 0; } }"
                )
                File(extDestDir, "content.js").writeText(js, Charsets.UTF_8)
            }
            val manifestSrc = File(extSrcDir, "manifest.json")
            if (manifestSrc.isFile) {
                @Suppress("UNCHECKED_CAST")
                val json = JsonSlurper().parse(manifestSrc) as MutableMap<String, Any?>
                json["browser_specific_settings"] = mapOf(
                    "gecko" to mapOf(
                        "id" to "blockidle@trinityds.com.br",
                        "strict_min_version" to "128.0"
                    )
                )
                File(extDestDir, "manifest.json").writeText(
                    JsonOutput.prettyPrint(JsonOutput.toJson(json)),
                    Charsets.UTF_8
                )
            }
        }

        if (panelSrcHtml.isFile) {
            panelDestDir.mkdirs()
            panelSrcHtml.copyTo(File(panelDestDir, "blockidle_panel.html"), overwrite = true)
            val fallbackSrc = File(extSrcDir, "catalog_fallback.js")
            if (fallbackSrc.isFile) {
                fallbackSrc.copyTo(File(panelDestDir, "catalog_fallback.js"), overwrite = true)
            }
        }
    }
}

tasks.named("preBuild").configure {
    dependsOn(syncSharedWebAssets)
}

val keystorePropertiesFile = rootProject.file("keystore.properties")
val keystoreProperties = Properties().apply {
    if (keystorePropertiesFile.isFile) {
        keystorePropertiesFile.reader(Charsets.UTF_8).use { load(it) }
    }
}
val hasReleaseSigning = keystorePropertiesFile.isFile &&
    !keystoreProperties.getProperty("storeFile").isNullOrBlank() &&
    !keystoreProperties.getProperty("keyAlias").isNullOrBlank()
val arm64Only = (project.findProperty("abiArm64Only") as? String)?.toBoolean() == true

android {
    namespace = "br.com.trinityds.idlenav"
    compileSdk = 36

    defaultConfig {
        applicationId = "br.com.trinityds.idlenav"
        minSdk = 26
        targetSdk = 36
        versionCode = 2
        versionName = "1.0.0"

        ndk {
            abiFilters += if (arm64Only) listOf("arm64-v8a") else listOf("arm64-v8a", "x86_64")
        }
    }

    signingConfigs {
        create("release") {
            if (hasReleaseSigning) {
                storeFile = file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            ndk {
                debugSymbolLevel = "SYMBOL_TABLE"
            }
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.02.00")
    implementation(composeBom)

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.10.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")

    implementation("org.mozilla.geckoview:geckoview:145.0.20251106194447")

    debugImplementation("androidx.compose.ui:ui-tooling")
}
