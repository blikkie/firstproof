plugins {
  alias(libs.plugins.android.application)
  alias(libs.plugins.compose.compiler)
  alias(libs.plugins.kotlin.serialization)
}

android {
  namespace = "photo.firstproof.camera"
  compileSdk = 37
  defaultConfig {
    applicationId = "photo.firstproof.camera"
    minSdk = 34
    targetSdk = 36
    versionCode = 1
    versionName = "1.0"
  }

  buildTypes {
    release {
      isMinifyEnabled = false
      proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
    }
  }
  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }
  buildFeatures {
    compose = true
    aidl = false
    buildConfig = false
    shaders = false
  }

  sourceSets {
    getByName("main") {
      assets.srcDir(rootProject.projectDir.parentFile.resolve("assets/lensfun"))
    }
  }

  packaging {
    resources {
      excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
  }

  testOptions {
    unitTests.isReturnDefaultValues = true
    unitTests.all {
      val repoRoot = rootProject.projectDir.parentFile
      val searchPath = "$repoRoot/target/debug:$repoRoot/target/release"
      it.systemProperty("jna.library.path", searchPath)
      it.systemProperty("java.library.path", searchPath)
      it.environment("LD_LIBRARY_PATH", searchPath)
    }
  }
}

kotlin {
  jvmToolchain(17)
}

abstract class VerifyRustNativeLibsTask : DefaultTask() {
  @get:org.gradle.api.tasks.Internal
  abstract val repoRootDir: org.gradle.api.file.DirectoryProperty

  @get:org.gradle.api.tasks.Internal
  abstract val checkMode: org.gradle.api.provider.Property<String>

  @org.gradle.api.tasks.TaskAction
  fun verify() {
    val repoRoot = repoRootDir.get().asFile
    val crateDirs = listOf("firstproof-core", "firstproof-engine", "firstproof-app-core")
      .map { name -> repoRoot.resolve(name) }

    val srcMtime = crateDirs
      .map { dir -> dir.resolve("src") }
      .filter { dir -> dir.exists() }
      .flatMap { dir ->
        dir.walkTopDown()
          .filter { f ->
            f.isFile && (
              (f.extension == "rs" && !f.path.contains("/bin/") && !f.path.contains("\\bin\\")) ||
                f.extension == "icc"
              )
          }
          .toList()
      }
      .maxOfOrNull { f -> f.lastModified() } ?: 0L

    val shaderMtime = crateDirs
      .map { dir -> dir.resolve("shaders") }
      .filter { dir -> dir.exists() }
      .flatMap { dir ->
        dir.walkTopDown()
          .filter { f -> f.isFile && f.extension == "wgsl" }
          .toList()
      }
      .maxOfOrNull { f -> f.lastModified() } ?: 0L

    val manifestMtime = (crateDirs.map { dir -> dir.resolve("Cargo.toml") } + repoRoot.resolve("Cargo.lock"))
      .filter { f -> f.isFile }
      .maxOfOrNull { f -> f.lastModified() } ?: 0L

    val newestRustMtime = maxOf(srcMtime, shaderMtime, manifestMtime)

    when (checkMode.get()) {
      "host" -> {
        val candidates = listOf(
          "target/debug/libfirstproof_core.so",
          "target/release/libfirstproof_core.so",
          "target/debug/libfirstproof_core.dylib",
          "target/release/libfirstproof_core.dylib"
        ).map { rel -> repoRoot.resolve(rel) }.filter { f -> f.exists() }
        if (candidates.isEmpty()) {
          throw org.gradle.api.GradleException(
            "Missing host native library for Android JNA tests. Run: cargo build -p firstproof-core"
          )
        }
        val activeLib = candidates.first()
        if (newestRustMtime > activeLib.lastModified()) {
          throw org.gradle.api.GradleException(
            "Stale host native library (${activeLib.relativeTo(repoRoot)}) is older than Rust sources. Run: cargo build -p firstproof-core"
          )
        }
      }
      "android" -> {
        val jniLibsDir = repoRoot.resolve("android/app/src/main/jniLibs")
        val nativeLibs = if (jniLibsDir.exists()) {
          jniLibsDir.walkTopDown()
            .filter { f -> f.isFile && f.name == "libfirstproof_core.so" }
            .toList()
        } else {
          emptyList()
        }
        if (nativeLibs.isEmpty()) {
          throw org.gradle.api.GradleException(
            "Missing Android native library (android/app/src/main/jniLibs/*/libfirstproof_core.so). Run: make build-android-core"
          )
        }
        val stale = nativeLibs.firstOrNull { lib -> newestRustMtime > lib.lastModified() }
        if (stale != null) {
          throw org.gradle.api.GradleException(
            "Stale Android native library (${stale.relativeTo(repoRoot)}) is older than Rust sources. Run: make build-android-core"
          )
        }
      }
      else -> throw org.gradle.api.GradleException("Unknown VerifyRustNativeLibsTask mode: ${checkMode.get()}")
    }
  }
}

val verifyHostNativeLibs = tasks.register<VerifyRustNativeLibsTask>("verifyHostNativeLibs") {
  repoRootDir.set(rootProject.layout.projectDirectory.dir(".."))
  checkMode.set("host")
  outputs.upToDateWhen { false }
}

val verifyAndroidNativeLibs = tasks.register<VerifyRustNativeLibsTask>("verifyAndroidNativeLibs") {
  repoRootDir.set(rootProject.layout.projectDirectory.dir(".."))
  checkMode.set("android")
  outputs.upToDateWhen { false }
}

tasks.withType<org.gradle.api.tasks.testing.Test>().configureEach {
  dependsOn(verifyHostNativeLibs)
}

tasks.matching { it.name.startsWith("merge") && it.name.endsWith("JniLibFolders") }.configureEach {
  dependsOn(verifyAndroidNativeLibs)
}

dependencies {
  val composeBom = platform(libs.androidx.compose.bom)
  implementation(composeBom)
  androidTestImplementation(composeBom)

  // Core Android dependencies
  implementation(libs.androidx.core.ktx)
  implementation(libs.androidx.lifecycle.runtime.ktx)
  implementation(libs.androidx.activity.compose)

  // Arch Components
  implementation(libs.androidx.lifecycle.runtime.compose)
  implementation(libs.androidx.lifecycle.viewmodel.compose)

  // Compose
  implementation(libs.androidx.compose.ui)
  implementation(libs.androidx.compose.ui.tooling.preview)
  implementation(libs.androidx.compose.material3)
  // Tooling
  debugImplementation(libs.androidx.compose.ui.tooling)
  // Instrumented tests
  androidTestImplementation(libs.androidx.compose.ui.test.junit4)
  debugImplementation(libs.androidx.compose.ui.test.manifest)

  // Local tests: jUnit, coroutines, Android runner
  testImplementation(libs.junit)
  testImplementation(libs.kotlinx.coroutines.test)

  // Instrumented tests: jUnit rules and runners
  androidTestImplementation(libs.androidx.test.core)
  androidTestImplementation(libs.androidx.test.ext.junit)
  androidTestImplementation(libs.androidx.test.runner)
  androidTestImplementation(libs.androidx.test.espresso.core)

  // Navigation
  implementation(libs.androidx.navigation3.ui)
  implementation(libs.androidx.navigation3.runtime)
  implementation(libs.androidx.lifecycle.viewmodel.navigation3)

  // Google ML Kit on-device Vision (physical focus/metering assistance)
  implementation(libs.mlkit.face.detection)

  // UniFFI native bridge runtime (JNA Android AAR)
  // Native bridge: UniFFI uses JNA on Android (AAR contains Android arm64-v8a libjnidispatch.so)
  implementation("net.java.dev.jna:jna:${libs.versions.jna.get()}@aar")
  testImplementation("net.java.dev.jna:jna:${libs.versions.jna.get()}")
}
