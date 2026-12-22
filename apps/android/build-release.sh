#!/usr/bin/env bash
# Build the signed release ARM64 APK for org.baremetal.llm.
# 1. Builds platform/android (Rust JNI cdylib) with cargo-ndk in release mode.
# 2. Copies libbmllm_android.so into app/src/main/jniLibs/arm64-v8a.
# 3. Runs the Gradle wrapper assembleRelease (R8, debuggable false).
#
# Signing modes:
#   --dev      Release-optimized APK signed with a local developer key generated
#              on first use under ~/.bmllm-android/. A random password is stored
#              in the git-ignored apps/android/keystore.properties. The APK is
#              named baremetal.llm-<VERSION>-android-arm64-dev-signed.apk.
#   (default)  Official production release. Refuses to build unless signing
#              values come from BMLLM_RELEASE_* environment variables or from
#              apps/android/keystore.properties with bmllm.release.production=true.
#              It never generates a key and has no default password.
#
# Pass --ounpu to package integrations/ounpu-android/jni instead and write
# app-release-ounpu.apk (or
# baremetal.llm-<VERSION>-android-arm64-ounpu-dev-signed.apk with --dev); the
# standard library is restored afterwards.
set -euo pipefail

# Never trace credential handling: bash -x or an inherited SHELLOPTS=xtrace
# would otherwise print passwords and keystore.properties values.
if set -o | grep -q 'xtrace *on' || [[ "${SHELLOPTS:-}" == *xtrace* ]]; then
  set +x
  echo "build-release.sh: warning: tracing is disabled to protect signing secrets" >&2
fi

disable_xtrace() {
  case "$-" in
    *x*) set +x ;;
  esac
}

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ANDROID_DIR="$ROOT/apps/android"
SIGNING_PROPS="$ANDROID_DIR/keystore.properties"
REPO_VERSION="$(tr -d '[:space:]' < "$ROOT/VERSION")"
if [[ ! "$REPO_VERSION" =~ ^[0-9A-Za-z._-]+$ ]]; then
  echo "build-release.sh: unsupported VERSION value in repository VERSION file" >&2
  exit 1
fi

SIGNING_MODE="production"
OUNPU=0
CHECK_ARGS_ONLY=0
GRADLE_ARGS=()

refuse() {
  echo "build-release.sh: $*" >&2
  exit 1
}

parse_args() {
  local arg pending_project_prop=0
  for arg in "$@"; do
    if [ "$pending_project_prop" -eq 1 ]; then
      case "$arg" in
        bmllm.signing.mode|bmllm.signing.mode=*)
          refuse "refusing extra Gradle argument that overrides bmllm.signing.mode: -P $arg" ;;
        android.injected.signing*)
          refuse "refusing extra Gradle argument that sets an Android injected signing property: -P $arg" ;;
      esac
      GRADLE_ARGS+=("$arg")
      pending_project_prop=0
      continue
    fi
    case "$arg" in
      --dev) SIGNING_MODE="dev" ;;
      --ounpu) OUNPU=1 ;;
      --check-args-only) CHECK_ARGS_ONLY=1 ;;
      -Pbmllm.signing.mode|-Pbmllm.signing.mode=*)
        refuse "refusing extra Gradle argument that overrides bmllm.signing.mode: $arg" ;;
      --project-prop=bmllm.signing.mode|--project-prop=bmllm.signing.mode=*)
        refuse "refusing extra Gradle argument that overrides bmllm.signing.mode: $arg" ;;
      -Pandroid.injected.signing*)
        refuse "refusing extra Gradle argument that sets an Android injected signing property: $arg" ;;
      --project-prop=android.injected.signing*)
        refuse "refusing extra Gradle argument that sets an Android injected signing property: $arg" ;;
      -I|-I*|--init-script|--init-script=*|-b|-b*|--build-file|--build-file=*|\
      -c|--settings-file|--settings-file=*|-p|--project-dir|--project-dir=*|\
      --include-build|--include-build=*|-D*|--system-prop|--system-prop=*)
        # These load other build logic or JVM properties that could change
        # signing independently of bmllm.signing.mode (review Lh-5).
        refuse "refusing extra Gradle argument that can change build logic: $arg" ;;
      -P|--project-prop)
        pending_project_prop=1
        GRADLE_ARGS+=("$arg")
        ;;
      *) GRADLE_ARGS+=("$arg") ;;
    esac
  done
}

parse_args "$@"
if [ "$CHECK_ARGS_ONLY" -eq 1 ]; then
  exit 0
fi

prop_value() {
  disable_xtrace
  local key="$1" file="$2" line
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line%$'\r'}"
    case "$line" in
      ''|'#'*|'!'*) continue ;;
    esac
    if [ "${line#"$key="}" != "$line" ]; then
      printf '%s' "${line#"$key="}"
      return 0
    fi
  done < "$file"
  return 1
}

check_no_tracked_signing_files() {
  if ! command -v git >/dev/null 2>&1; then
    return 0
  fi
  if ! git -C "$ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    return 0
  fi
  local tracked
  local bad=""
  while IFS= read -r tracked; do
    [ -n "$tracked" ] || continue
    case "$tracked" in
      keystore.properties|*/keystore.properties|*.jks|*.keystore|*.p12)
        bad="$bad $tracked" ;;
    esac
  done <<< "$(git -C "$ROOT" ls-files)"
  if [ -n "$bad" ]; then
    refuse "refusing build: signing material is tracked by git:$bad"
  fi
}

validate_production_credentials() {
  disable_xtrace
  local any_env=0
  local var
  for var in BMLLM_RELEASE_STORE_FILE BMLLM_RELEASE_STORE_PASSWORD BMLLM_RELEASE_KEY_ALIAS BMLLM_RELEASE_KEY_PASSWORD; do
    if [ -n "${!var:-}" ]; then
      any_env=1
    fi
  done
  if [ "$any_env" -eq 1 ]; then
    local missing=""
    [ -n "${BMLLM_RELEASE_STORE_FILE:-}" ] || missing="$missing BMLLM_RELEASE_STORE_FILE"
    [ -n "${BMLLM_RELEASE_STORE_PASSWORD:-}" ] || missing="$missing BMLLM_RELEASE_STORE_PASSWORD"
    [ -n "${BMLLM_RELEASE_KEY_ALIAS:-}" ] || missing="$missing BMLLM_RELEASE_KEY_ALIAS"
    if [ -n "$missing" ]; then
      refuse "refusing production release: incomplete production signing environment variables; missing:$missing."
    fi
    return 0
  fi
  if [ -f "$SIGNING_PROPS" ] && [ "$(prop_value bmllm.release.production "$SIGNING_PROPS" || true)" = "true" ]; then
    local missing=""
    [ -n "$(prop_value bmllm.release.storeFile "$SIGNING_PROPS" || true)" ] || missing="$missing bmllm.release.storeFile"
    [ -n "$(prop_value bmllm.release.storePassword "$SIGNING_PROPS" || true)" ] || missing="$missing bmllm.release.storePassword"
    [ -n "$(prop_value bmllm.release.keyAlias "$SIGNING_PROPS" || true)" ] || missing="$missing bmllm.release.keyAlias"
    if [ -n "$missing" ]; then
      refuse "refusing production release: apps/android/keystore.properties sets bmllm.release.production=true but is missing:$missing."
    fi
    return 0
  fi
  refuse "refusing production release: no production signing credentials. Set BMLLM_RELEASE_STORE_FILE, BMLLM_RELEASE_STORE_PASSWORD and BMLLM_RELEASE_KEY_ALIAS (optionally BMLLM_RELEASE_KEY_PASSWORD), or provide apps/android/keystore.properties with bmllm.release.production=true; use --dev for a local developer-signed build."
}

random_password() {
  disable_xtrace
  if command -v openssl >/dev/null 2>&1; then
    openssl rand -hex 24
  else
    od -An -N24 -tx1 /dev/urandom | tr -d ' \n'
  fi
}

prepare_dev_signing() {
  disable_xtrace
  local store_file store_pass key_alias key_pass
  if [ -f "$SIGNING_PROPS" ]; then
    local production mode
    production="$(prop_value bmllm.release.production "$SIGNING_PROPS" || true)"
    mode="$(prop_value bmllm.release.mode "$SIGNING_PROPS" || true)"
    if [ "$production" != "false" ] || [ "$mode" != "dev" ]; then
      refuse "refusing --dev: apps/android/keystore.properties exists but is not a dev signing file; move it aside or use production mode."
    fi
    store_file="$(prop_value bmllm.release.storeFile "$SIGNING_PROPS" || true)"
    store_pass="$(prop_value bmllm.release.storePassword "$SIGNING_PROPS" || true)"
    key_alias="$(prop_value bmllm.release.keyAlias "$SIGNING_PROPS" || true)"
    key_pass="$(prop_value bmllm.release.keyPassword "$SIGNING_PROPS" || true)"
    if [ -z "$store_file" ] || [ -z "$store_pass" ] || [ -z "$key_alias" ] || [ -z "$key_pass" ]; then
      refuse "refusing --dev: apps/android/keystore.properties is incomplete; move it aside to generate a new local developer key."
    fi
  else
    store_file="$HOME/.bmllm-android/bmllm-dev.keystore"
    store_pass="$(random_password)"
    key_alias="bmllm-dev"
    key_pass="$store_pass"
    local old_umask tmp
    old_umask="$(umask)"
    umask 077
    tmp="$SIGNING_PROPS.tmp.$$"
    cat > "$tmp" <<EOF
# Local developer signing for build-release.sh --dev. Never commit this file.
bmllm.release.mode=dev
bmllm.release.production=false
bmllm.release.storeFile=$store_file
bmllm.release.storePassword=$store_pass
bmllm.release.keyAlias=$key_alias
bmllm.release.keyPassword=$key_pass
EOF
    chmod 600 "$tmp"
    mv "$tmp" "$SIGNING_PROPS"
    umask "$old_umask"
  fi
  if [ ! -f "$store_file" ]; then
    mkdir -p "$(dirname "$store_file")"
    chmod 700 "$(dirname "$store_file")"
    BMLLM_DEV_STORE_PASS="$store_pass" BMLLM_DEV_KEY_PASS="$key_pass" \
      keytool -genkeypair \
        -keystore "$store_file" \
        -alias "$key_alias" \
        -keyalg RSA -keysize 2048 -validity 10000 \
        -storepass:env BMLLM_DEV_STORE_PASS \
        -keypass:env BMLLM_DEV_KEY_PASS \
        -dname "CN=baremetal.llm Developer, OU=Dev, O=baremetal.llm, L=Local, ST=Local, C=US"
  fi
}

latest_build_tools_version() {
  local latest
  latest="$(ls -1 "$SDK/build-tools" 2>/dev/null | sort -V | tail -n 1 || true)"
  if [ -z "$latest" ]; then
    refuse "apksigner not found: no build-tools under ANDROID_HOME."
  fi
  printf '%s' "$latest"
}

sha256_file() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  else
    shasum -a 256 "$file" | awk '{print $1}'
  fi
}

verify_and_checksum_apk() {
  local apk="$1"
  local base sum sha_file latest apksigner certs sha_lines
  if [ ! -f "$apk" ]; then
    refuse "expected APK not found: $(basename "$apk")"
  fi
  base="$(basename "$apk")"
  sum="$(sha256_file "$apk")"
  sha_file="${apk}.sha256"
  printf '%s  %s\n' "$sum" "$base" > "$sha_file"
  latest="$(latest_build_tools_version)"
  apksigner="$SDK/build-tools/$latest/apksigner"
  if [ ! -x "$apksigner" ]; then
    refuse "apksigner not found in build-tools $latest."
  fi
  if ! certs="$("$apksigner" verify --print-certs "$apk" 2>&1)"; then
    printf '%s\n' "$certs" >&2
    refuse "apksigner verify failed for $base."
  fi
  sha_lines="$(printf '%s\n' "$certs" | grep -F 'certificate SHA-256 digest:' || true)"
  if [ -z "$sha_lines" ]; then
    refuse "apksigner reported no certificate SHA-256 digest for $base."
  fi
  echo "SHA-256:   $sum  $base"
  echo "Checksum:  $(basename "$sha_file")"
  printf '%s\n' "$sha_lines"
}

check_no_tracked_signing_files
if [ "$SIGNING_MODE" = "dev" ]; then
  prepare_dev_signing
else
  validate_production_credentials
fi

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
export ANDROID_HOME="$SDK"
export ANDROID_SDK_ROOT="$SDK"
if [ -d "$SDK/ndk/28.2.13676358" ]; then
  export ANDROID_NDK_HOME="$SDK/ndk/28.2.13676358"
fi

if [ ! -f "$ANDROID_DIR/local.properties" ]; then
  echo "sdk.dir=$SDK" > "$ANDROID_DIR/local.properties"
fi

JNI_LIB_DIR="$ANDROID_DIR/app/src/main/jniLibs/arm64-v8a"
JNI_LIB="$JNI_LIB_DIR/libbmllm_android.so"
STANDARD_SO="$ROOT/platform/android/target/aarch64-linux-android/release/libbmllm_android.so"

mkdir -p "$JNI_LIB_DIR"
(cd "$ROOT/platform/android" && cargo ndk -t arm64-v8a build --release)
"$ROOT/tools/android-jni-symbols.sh" "$STANDARD_SO"
cp "$STANDARD_SO" "$JNI_LIB"

APK="$ANDROID_DIR/app/build/outputs/apk/release/app-release.apk"
if [ "$OUNPU" -eq 1 ]; then
  OUNPU_DIR="$ROOT/integrations/ounpu-android/jni"
  OUNPU_SO="$ROOT/integrations/ounpu-android/target/aarch64-linux-android/release/libbmllm_android_ounpu.so"
  # Gradle always writes app-release.apk. Set a standard one aside and put it
  # back, so that name never refers to an OUNPU build.
  APK_KEPT="$ANDROID_DIR/app/build/app-release-standard.kept.apk"
  rm -f "$APK_KEPT"
  if [ -f "$APK" ]; then mv "$APK" "$APK_KEPT"; fi
  restore_standard() {
    cp -f "$STANDARD_SO" "$JNI_LIB"
    rm -f "$APK"
    if [ -f "$APK_KEPT" ]; then mv "$APK_KEPT" "$APK"; fi
  }
  trap restore_standard EXIT
  (cd "$OUNPU_DIR" && cargo ndk -t arm64-v8a build --release)
  "$ROOT/tools/android-jni-symbols.sh" "$OUNPU_SO"
  cp "$OUNPU_SO" "$JNI_LIB"
fi

# Assemble third-party notices into the APK assets. The generated file is
# git-ignored and rebuilt on every release build.
"$ROOT/tools/release/notices.sh" "$ANDROID_DIR/app/src/main/assets/THIRD_PARTY_NOTICES.txt"

if [ "${#GRADLE_ARGS[@]}" -gt 0 ]; then
  (cd "$ANDROID_DIR" && ./gradlew assembleRelease assembleReleaseAndroidTest "${GRADLE_ARGS[@]}" "-Pbmllm.signing.mode=$SIGNING_MODE")
else
  (cd "$ANDROID_DIR" && ./gradlew assembleRelease assembleReleaseAndroidTest "-Pbmllm.signing.mode=$SIGNING_MODE")
fi

if [ "$OUNPU" -eq 1 ]; then
  if [ "$SIGNING_MODE" = "dev" ]; then
    FINAL_APK="$ANDROID_DIR/app/build/outputs/apk/release/baremetal.llm-${REPO_VERSION}-android-arm64-ounpu-dev-signed.apk"
  else
    FINAL_APK="$ANDROID_DIR/app/build/outputs/apk/release/app-release-ounpu.apk"
  fi
  mv "$APK" "$FINAL_APK"
else
  if [ "$SIGNING_MODE" = "dev" ]; then
    FINAL_APK="$ANDROID_DIR/app/build/outputs/apk/release/baremetal.llm-${REPO_VERSION}-android-arm64-dev-signed.apk"
    rm -f "$FINAL_APK"
    mv "$APK" "$FINAL_APK"
  else
    FINAL_APK="$APK"
  fi
fi
case "$(basename "$FINAL_APK")" in
  *dev-signed*)
    if [ "$SIGNING_MODE" != "dev" ]; then
      refuse "production APK must not be named dev-signed: $(basename "$FINAL_APK")"
    fi
    ;;
  *)
    if [ "$SIGNING_MODE" = "dev" ]; then
      refuse "dev APK must be named dev-signed: $(basename "$FINAL_APK")"
    fi
    ;;
esac
TEST_APK="$ANDROID_DIR/app/build/outputs/apk/androidTest/release/app-release-androidTest.apk"
echo "APK:      $FINAL_APK"
echo "Test APK: $TEST_APK"
verify_and_checksum_apk "$FINAL_APK"
verify_and_checksum_apk "$TEST_APK"
