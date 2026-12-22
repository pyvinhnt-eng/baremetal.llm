# R8 rules for the release-mode instrumentation test APK.
# Keep the JUnit regression test class and its annotations discoverable by
# BenchInstrumentation's reflection-based test runner.
-keep class org.baremetal.llm.AndroidRegressionTest { *; }
-keepattributes *Annotation*
