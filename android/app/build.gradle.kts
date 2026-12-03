import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val syncSharedWebAssets by tasks.registering {
    val repoRoot = rootProject.projectDir.parentFile
    val extSrcDir = file("${repoRoot}/extensions/blockidle-estado-extensao/v2")
    val panelSrcHtml = file("${repoRoot}/src/blockidle_panel.html")
    val panelDestDir = file("src/main/assets/panel")

    inputs.file(panelSrcHtml)
    outputs.dir(panelDestDir)

    doLast {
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
        versionCode = 4
        versionName = "1.0.2"

        ndk {
            abiFilters += if (arm64Only) listOf("arm64-v8a") else listOf("arm64-v8a", "x86_64")
        }
    }

    flavorDimensions += "distribution"
    productFlavors {
        create("play") {
            dimension = "distribution"
            buildConfigField("String", "UPDATE_CHANNEL", "\"play\"")
        }
        create("github") {
            dimension = "distribution"
            buildConfigField("String", "UPDATE_CHANNEL", "\"github\"")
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
    implementation("androidx.fragment:fragment-ktx:1.8.5")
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

    "playImplementation"("com.google.android.play:app-update-ktx:2.1.0")

    debugImplementation("androidx.compose.ui:ui-tooling")
}
