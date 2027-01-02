# Oviyan for Android (early, not released)

Android 10 (API 29) and newer. Only arm64 is built so far.

```bash
export ANDROID_NDK_HOME=<sdk>/ndk/<version>
cargo ndk -t arm64-v8a -P 29 -o android/oviyan/src/main/jniLibs build --release -p oviyan-ffi
cd android && ./gradlew :demo:installRelease
adb shell am start -n io.oviyan.demo/.MainActivity --ez bench true   # timings go to logcat, tag oviyanbench
```
