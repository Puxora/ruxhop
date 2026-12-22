plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val repo = rootProject.projectDir.parentFile
val cargoLock = repo.resolve("Cargo.lock")
val platformVerifierVersion = cargoLock.readLines()
    .dropWhile { it != "name = \"rustls-platform-verifier-android\"" }
    .getOrNull(1)?.substringAfter('"')?.substringBefore('"')
    ?: error("rustls-platform-verifier-android is missing from Cargo.lock")
val releaseVersion = repo.resolve("Cargo.toml").readLines()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')
val (major, minor, patch) = releaseVersion.split('.').map(String::toInt)
val rustAbis = providers.gradleProperty("ruxhopAbis").orElse("arm64-v8a").get().split(',')
require(rustAbis.all { it in setOf("arm64-v8a", "x86_64") }) { "Unsupported Android ABI" }
val cargoJni = layout.buildDirectory.dir("intermediates/rust/jniLibs")
val generatedJni = layout.buildDirectory.dir("generated/rust/jniLibs")
val androidMinSdk = 26
val androidNdkVersion = "28.2.13676358"

android {
    namespace = "app.ruxhop.android"
    compileSdk = 36
    ndkVersion = androidNdkVersion

    defaultConfig {
        applicationId = "app.ruxhop.android"
        minSdk = androidMinSdk
        targetSdk = 35
        versionCode = major * 1_000_000 + minor * 1_000 + patch
        versionName = releaseVersion
        ndk.abiFilters += rustAbis
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
    }

    sourceSets.getByName("main").jniLibs.srcDir(generatedJni)
}

kotlin {
    jvmToolchain(17)
}

val buildRust by tasks.registering(Exec::class) {
    workingDir(repo)
    val targets = rustAbis.flatMap { listOf("-t", it) }
    commandLine(listOf("cargo", "ndk") + targets + listOf(
        "--platform", androidMinSdk.toString(), "-o", cargoJni.get().asFile.absolutePath,
        "build", "--locked", "--release", "-p", "ruxhop-android",
    ))
    inputs.files(repo.resolve("Cargo.toml"), cargoLock)
    inputs.files(fileTree(repo) {
        include("crates/core/**", "crates/client/**", "crates/wire/**", "android/native/**")
    })
    inputs.property("abis", rustAbis)
    inputs.property("platform", androidMinSdk)
    inputs.property("ndkVersion", androidNdkVersion)
    outputs.dir(cargoJni)
}

val syncRustLibrary by tasks.registering(Sync::class) {
    dependsOn(buildRust)
    from(cargoJni) {
        include(rustAbis.map { "$it/libruxhop_android.so" })
    }
    into(generatedJni)
}
tasks.named("preBuild") {
    dependsOn(syncRustLibrary)
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.10.01"))
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.4")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended:1.7.8")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.8.1")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    implementation("org.rustls:rustls-platform-verifier:$platformVerifierVersion")
    testImplementation("junit:junit:4.13.2")
}
