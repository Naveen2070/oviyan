plugins {
    id("com.android.application")
}

android {
    namespace = "io.oviyan.demo"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.oviyan.demo"
        minSdk = 29
        targetSdk = 36
        versionName = "0.0"
        versionCode = 1
    }
    buildTypes {
        release {
            // a demo: signed with the debug key so it installs, not shrunk
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

dependencies {
    implementation(project(":oviyan"))
}
