import groovy.json.JsonSlurper
import java.util.Properties

plugins {
    alias(libs.plugins.android)
    alias(libs.plugins.compose)
    alias(libs.plugins.serialization)
}

val repo: File = rootDir.resolve("../..")
val version = "0.2.0"
val sdk = System.getenv("ANDROID_HOME") ?: "${System.getProperty("user.home")}/Library/Android/sdk"

/** Слова и шейдер волны — те же файлы, что у сайта. */
abstract class CopyShared : DefaultTask() {
    @get:InputDirectory @get:PathSensitive(PathSensitivity.RELATIVE) abstract val words: DirectoryProperty
    @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val shader: RegularFileProperty
    @get:OutputDirectory abstract val into: DirectoryProperty
    @TaskAction fun copy() {
        val out = into.get().asFile.apply { deleteRecursively(); mkdirs() }
        words.get().asFile.copyRecursively(out.resolve("words"))
        val text = shader.get().asFile.readText()
        // Поверх обложки волна — только свет, без своего фона: сайт для этого смешивает слои в CSS
        val last = "col = uLight > 0.5 ? uC0"
        val frag = text.substringAfter("export const FRAG = `").substringBefore("`").trim()
        require(last in frag && "gl_FragColor = vec4(col, 1.0);" in frag) { "шейдер сайта изменился: поправьте app/build.gradle.kts" }
        out.resolve("wave.frag").writeText(
            frag.replace("uniform float uLight;", "uniform float uLight;\nuniform float uAdditive;")
                .replace(last, "if (uAdditive > 0.5) col -= base;\n  $last")
                .replace("gl_FragColor = vec4(col, 1.0);", "gl_FragColor = vec4(col, 1.0 - uAdditive);"),
        )
    }
}
val copyShared = tasks.register<CopyShared>("copyShared") {
    words = repo.resolve("apps/ui/i18n/locales")
    shader = repo.resolve("apps/ui/app/lib/wave/shader.ts")
}

val cpus = ((findProperty("dw.abis") as String?) ?: "arm64-v8a,armeabi-v7a,x86_64").split(",")

/** Ядро crates/client под Android. Нужны `rustup target add …-linux-android` и `cargo install cargo-ndk`. */
abstract class BuildCore @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE) abstract val sources: ConfigurableFileCollection
    @get:Input abstract val abis: ListProperty<String>
    @get:Internal abstract val from: DirectoryProperty
    @get:Internal abstract val ndk: Property<String>
    @get:OutputDirectory abstract val into: DirectoryProperty
    @TaskAction fun build() {
        val out = into.get().asFile.apply { deleteRecursively(); mkdirs() }
        exec.exec {
            workingDir = from.get().asFile
            // Ключ реестра этой сборке не нужен, а cargo-ndk при сбое печатает всё окружение
            environment.keys.removeAll { it.endsWith("_TOKEN") }
            environment("ANDROID_NDK_HOME", ndk.get())
            commandLine(listOf("nice", "cargo", "ndk") + abis.get().flatMap { listOf("-t", it) } + listOf("--platform", "26", "--link-libcxx-shared", "-o", out.path, "build", "-p", "dalywave-ffi", "--release", "-j", "4"))
        }
    }
}
// Готовые .so вместо сборки: ./gradlew … -Pdw.core=<папка jniLibs>
val readyCore = findProperty("dw.core") as String?
val buildCore = tasks.register<BuildCore>("buildCore") {
    from = repo.resolve("crates/client")
    sources.from(fileTree(repo.resolve("crates")) { include("**/*.rs", "**/Cargo.toml", "**/Cargo.lock"); exclude("**/target/**", "server/**") })
    abis = cpus
    ndk = "$sdk/ndk/27.2.12479018"
}
androidComponents.onVariants {
    it.sources.assets?.addGeneratedSourceDirectory(copyShared, CopyShared::into)
    if (readyCore == null) it.sources.jniLibs?.addGeneratedSourceDirectory(buildCore, BuildCore::into)
}

// Подпись та же, что у прежнего приложения: обновление ставится поверх него. Без ключа release — неподписанный
val keys = Properties().apply {
    listOf(rootProject.file("keystore.properties"), repo.resolve("apps/shell/gen/android/keystore.properties")).firstOrNull { it.exists() }?.inputStream()?.use(::load)
}
fun key(name: String, env: String): String? = keys.getProperty(name) ?: System.getenv(env)
val store = key("storeFile", "ANDROID_KEYSTORE_PATH")?.let(rootProject::file)?.takeIf { it.exists() }

// Адрес Firebase. Файла нет — приложение собирается без push
val google = file("google-services.json").takeIf { it.exists() }?.let { JsonSlurper().parse(it) as Map<*, *> }

android {
    namespace = "rest.daly.wave"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig {
        applicationId = "rest.daly.wave"
        minSdk = 26
        targetSdk = 36
        // Как у прежнего приложения: 0.1.19 → 1019
        versionCode = version.split(".").map(String::toInt).let { (a, b, c) -> a * 1_000_000 + b * 1_000 + c }
        versionName = version
        // Библиотеки AndroidX приносят .so и для процессоров, под которые ядра нет: туда приложение ставиться не должно
        ndk { abiFilters += cpus }
        // Сервер, с которым приложение открывается сразу: ./gradlew … -Pdw.server=https://…
        buildConfigField("String", "SERVER", "\"${findProperty("dw.server") ?: ""}\"")
        google?.let { g ->
            val client = (g["client"] as List<*>).map { it as Map<*, *> }.first { "rest.daly.wave" in it["client_info"].toString() }
            val project = g["project_info"] as Map<*, *>
            resValue("string", "google_app_id", (client["client_info"] as Map<*, *>)["mobilesdk_app_id"] as String)
            resValue("string", "google_api_key", ((client["api_key"] as List<*>).first() as Map<*, *>)["current_key"] as String)
            resValue("string", "gcm_defaultSenderId", project["project_number"] as String)
            resValue("string", "project_id", project["project_id"] as String)
        }
    }
    sourceSets["main"].kotlin.directories.add(if (google == null) "src/nopush/kotlin" else "src/push/kotlin")
    readyCore?.let { sourceSets["main"].jniLibs.directories.add(it) }
    if (google != null) for (type in listOf("debug", "release")) sourceSets[type].manifest.srcFile("src/push/AndroidManifest.xml")
    buildFeatures { compose = true; buildConfig = true; resValues = true }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    store?.let { f ->
        signingConfigs.create("release") {
            storeFile = f; storePassword = key("storePassword", "ANDROID_KEYSTORE_PASSWORD"); keyAlias = key("keyAlias", "ANDROID_KEY_ALIAS"); keyPassword = key("keyPassword", "ANDROID_KEY_PASSWORD")
        }
    }
    buildTypes {
        release { signingConfig = signingConfigs.findByName("release"); isMinifyEnabled = true; isShrinkResources = true; proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro") }
    }
}
kotlin {
    jvmToolchain(21)
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
        optIn.addAll("androidx.compose.material3.ExperimentalMaterial3Api", "androidx.compose.foundation.ExperimentalFoundationApi", "androidx.compose.foundation.layout.ExperimentalLayoutApi", "kotlinx.serialization.ExperimentalSerializationApi")
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.activity)
    implementation(libs.browser)
    implementation(libs.coil)
    implementation(libs.coil.okhttp)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.core.ktx)
    implementation(libs.coroutines)
    implementation(libs.lifecycle)
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.session)
    implementation(libs.nav3.runtime)
    implementation(libs.nav3.ui)
    implementation(libs.serialization)
    if (google != null) implementation(libs.firebase.messaging)
    testImplementation(libs.junit)
}
