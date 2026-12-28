param(
    [ValidateSet("debug", "release")]
    [string]$Mode = "release",
    [string[]]$Targets = @("arm64-v8a", "armeabi-v7a")
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$selfFix = "D:\Android\mingw-tools"
$env:PATH = "$selfFix;D:\Android\jdk17\bin;D:\Android\gradle-8.11.1\bin;$env:PATH"
$env:JAVA_HOME = "D:\Android\jdk17"
$env:ANDROID_HOME = "D:\Android\Sdk"
$env:ANDROID_SDK_ROOT = "D:\Android\Sdk"
$env:ANDROID_NDK_HOME = "D:\Android\Sdk\ndk\28.2.13676358"
$env:GRADLE_USER_HOME = "D:\Android\.gradle"
Remove-Item Env:CLANG_PATH -ErrorAction SilentlyContinue
$env:LIBCLANG_PATH = "D:\Android\libclang\libclang-18.1.1.data\platlib\clang\native"
$ndkClangInc = "D:\Android\Sdk\ndk\28.2.13676358\toolchains\llvm\prebuilt\windows-x86_64\lib\clang\19\include"
$env:C_INCLUDE_PATH = $ndkClangInc
$env:BINDGEN_EXTRA_CLANG_ARGS = "-isystem $($ndkClangInc -replace '\\','/')"

$jniDir = Join-Path $PSScriptRoot "app\src\main\jniLibs"
if (Test-Path $jniDir) {
    Remove-Item -Recurse -Force $jniDir
}
New-Item -ItemType Directory -Force -Path $jniDir | Out-Null
$ndkArgs = @()
foreach ($t in $Targets) {
    $ndkArgs += @("-t", $t)
}
$ndkArgs += @("--platform", "26", "-o", $jniDir, "build", "--lib")
if ($Mode -eq "release") {
    $ndkArgs += "--release"
}

Push-Location $repoRoot
try {
    Write-Host "==> Building Rust core (libytm_rs.so) for $($Targets -join ', ') [$Mode]"
    cargo ndk @ndkArgs
    if ($LASTEXITCODE -ne 0) {
        throw "cargo ndk build failed with exit code $LASTEXITCODE"
    }

    # Bundle libc++_shared.so from NDK sysroot for every built ABI (required by openh264 & GameActivity C++).
    $sysrootLib = "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\sysroot\usr\lib"
    $abiToTriple = @{
        "arm64-v8a"   = "aarch64-linux-android"
        "armeabi-v7a" = "arm-linux-androideabi"
        "x86_64"      = "x86_64-linux-android"
        "x86"         = "i686-linux-android"
    }
    foreach ($t in $Targets) {
        $triple = $abiToTriple[$t]
        if ($triple) {
            $srcCpp = Join-Path $sysrootLib "$triple\libc++_shared.so"
            $dstDir = Join-Path $jniDir $t
            if (Test-Path $srcCpp) {
                New-Item -ItemType Directory -Force -Path $dstDir | Out-Null
                Copy-Item $srcCpp (Join-Path $dstDir "libc++_shared.so") -Force
                Write-Host "==> Bundled libc++_shared.so for $t"
            } else {
                throw "Missing NDK libc++_shared.so at $srcCpp"
            }
        }
    }

    Write-Host "==> Building Android APK [$Mode]"
    Push-Location $PSScriptRoot
    try {
        $task = if ($Mode -eq "release") { "assembleRelease" } else { "assembleDebug" }
        & "D:\Android\gradle-8.11.1\bin\gradle.bat" $task --no-daemon --stacktrace
        if ($LASTEXITCODE -ne 0) {
            throw "Gradle $task failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }

    $apk = Get-ChildItem (Join-Path $PSScriptRoot "app\build\outputs\apk\$Mode") -Filter "*.apk" | Select-Object -First 1
    if ($apk) {
        Write-Host "==> APK ready: $($apk.FullName) ($([math]::Round($apk.Length / 1MB, 2)) MB)"
    }
} finally {
    Pop-Location
}
