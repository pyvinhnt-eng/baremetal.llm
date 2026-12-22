#!/usr/bin/env python3
"""Tests for tools/security/unsafe_inventory.py."""

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


THIS_DIR = Path(__file__).resolve().parent
SECURITY_DIR = THIS_DIR.parent
MODULE_PATH = SECURITY_DIR / "unsafe_inventory.py"

_spec = importlib.util.spec_from_file_location("unsafe_inventory", str(MODULE_PATH))
ui = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ui)


class LexingTests(unittest.TestCase):
    def test_line_comment_masked(self):
        src = "// unsafe { }\nfn ok() {}\n"
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertEqual(lex["masked"].count("\n"), 2)
        self.assertEqual(lex["line_comments"][0][0], 1)

    def test_block_comment_masked(self):
        src = "/* unsafe { } */\nfn ok() {}\n"
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertIn("fn ok()", lex["masked"])

    def test_nested_block_comment_masked(self):
        src = "/* outer /* inner unsafe { } */ still unsafe */\nfn ok() {}\n"
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertEqual(lex["masked"].count("\n"), 2)

    def test_double_quoted_string_masked(self):
        src = 'let s = "unsafe { }";\nfn ok() {}\n'
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertIn("fn ok()", lex["masked"])

    def test_escaped_quote_in_string(self):
        src = 'let s = "a \\" unsafe { } b";\nfn ok() {}\n'
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertIn("fn ok()", lex["masked"])

    def test_raw_string_masked(self):
        src = 'let s = r#"unsafe { " } "#;\nfn ok() {}\n'
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertIn("fn ok()", lex["masked"])

    def test_raw_string_multiple_hashes(self):
        src = 'let s = r###"unsafe { "# } "##"###;\nfn ok() {}\n'
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])
        self.assertIn("fn ok()", lex["masked"])

    def test_byte_and_c_strings_masked(self):
        src = 'let a = b"unsafe"; let b = br#"unsafe"#; let c = c"unsafe";\n'
        lex = ui.lex_rust(src)
        self.assertNotIn("unsafe", lex["masked"])

    def test_char_literal_masked_but_lifetime_kept(self):
        src = "fn f<'a>(x: &'a str) { let c = 'u'; let e = '\\n'; }\n"
        lex = ui.lex_rust(src)
        self.assertIn("'a", lex["masked"])
        self.assertIn("fn f", lex["masked"])
        self.assertNotIn("'u'", lex["masked"])
        self.assertNotIn("'\\n'", lex["masked"])

    def test_comment_markers_in_string_are_not_comments(self):
        src = 'let s = "// SAFETY: not a comment";\nfn ok() {}\n'
        lex = ui.lex_rust(src)
        self.assertEqual(lex["line_comments"], [])
        self.assertNotIn("SAFETY", lex["masked"])

    def test_string_markers_in_comment_are_not_strings(self):
        src = '// let s = "unterminated\nfn ok() {}\n'
        lex = ui.lex_rust(src)
        self.assertIn("fn ok()", lex["masked"])
        self.assertEqual(lex["strings"], [])

    def test_line_numbers_preserved(self):
        src = "a\n/* b\nc */\nunsafe {}\n"
        lex = ui.lex_rust(src)
        self.assertEqual(ui.offset_to_line(lex["starts"], lex["masked"].index("unsafe")), 4)


class DetectionTests(unittest.TestCase):
    def kinds(self, src, path="src/lib.rs"):
        return [(site["line"], site["kind"]) for site in ui.detect_sites(src, path)]

    def test_unsafe_in_comment_and_strings_not_counted(self):
        src = (
            "// unsafe { } unsafe fn f() {}\n"
            "/* unsafe { } /* unsafe impl Send for X {} */ */\n"
            'const A: &str = "unsafe { asm!(\"nop\") }";\n'
            'const B: &str = r#"unsafe { from_raw_parts(x, 1) }"#;\n'
            "const C: char = 'u';\n"
        )
        self.assertEqual(ui.detect_sites(src, "src/lib.rs"), [])

    def test_unsafe_block_and_fn_and_impl_and_trait(self):
        src = (
            "unsafe fn a() {\n"
            "    unsafe { foo(); }\n"
            "}\n"
            "pub unsafe fn b() {}\n"
            "unsafe extern \"C\" fn c() {}\n"
            "unsafe impl Send for X {}\n"
            "unsafe trait T {}\n"
        )
        kinds = [k for _, k in self.kinds(src)]
        self.assertEqual(kinds.count("unsafe_fn"), 3)
        self.assertEqual(kinds.count("unsafe_block"), 1)
        self.assertEqual(kinds.count("unsafe_impl"), 1)
        self.assertEqual(kinds.count("unsafe_trait"), 1)

    def test_asm_volatile_raw_ptr_static_mut(self):
        src = (
            "fn f() {\n"
            '    asm!("nop");\n'
            '    global_asm!("nop");\n'
            '    naked_asm!("nop");\n'
            "    core::ptr::read_volatile(p);\n"
            "    core::ptr::write_volatile(p, 1);\n"
            "    let s = from_raw_parts(p, 1);\n"
            "    let t = from_raw_parts_mut(q, 1);\n"
            "    ptr::copy_nonoverlapping(a, b, 1);\n"
            "    ptr::write_bytes(a, 0, 1);\n"
            "    ptr::read(a);\n"
            "    let y: u32 = transmute(x);\n"
            "}\n"
            "static mut G: u32 = 0;\n"
        )
        kinds = [k for _, k in self.kinds(src)]
        self.assertEqual(kinds.count("asm"), 3)
        self.assertEqual(kinds.count("volatile"), 2)
        self.assertEqual(kinds.count("static_mut"), 1)
        # read_volatile/write_volatile are volatile, not raw_ptr.
        self.assertEqual(kinds.count("raw_ptr"), 6)

    def test_ffi_kinds(self):
        src = (
            "extern \"C\" {\n"
            "    fn ext();\n"
            "}\n"
            "pub extern \"C\" fn exported() {}\n"
            "#[no_mangle]\n"
            "pub extern \"system\" fn jni(env: JNIEnv, handle: jlong) {\n"
            "    let raw = handle as *mut u8;\n"
            "    let m = model_handle as *mut u8;\n"
            "}\n"
            "#[no_mangle]\n"
            "pub extern \"system\" fn jni2(env: JNIEnv, handle: jlong) {}\n"
            "extern \"Rust\" fn not_ffi() {}\n"
            "unsafe extern \"C\" fn unsafe_ext() {}\n"
        )
        sites = ui.detect_sites(src, "src/lib.rs")
        ffi_lines = sorted(site["line"] for site in sites if site["kind"] == "ffi")
        # extern "C" block (1), extern "C" fn (4), #[no_mangle] (5),
        # extern "system" fn (6), #[no_mangle] (10), extern "system" fn (11),
        # unsafe extern "C" fn (13). JNIEnv/jlong mentions and handle casts
        # are not counted.
        self.assertEqual(ffi_lines, [1, 4, 5, 6, 10, 11, 13])
        self.assertIn((13, "unsafe_fn"), self.kinds(src))
        for site in sites:
            if site["kind"] == "ffi":
                self.assertEqual(site["safety_status"], "n/a")
                self.assertFalse(site["missing_safety"])
                self.assertIsNone(site["covered_by"])

    def test_safety_comment_in_contiguous_block_or_same_line(self):
        src = (
            "fn a() {\n"
            "    // SAFETY: six-line block first line\n"
            "    // line 2\n"
            "    // line 3\n"
            "    // line 4\n"
            "    // line 5\n"
            "    // line 6\n"
            "    unsafe { one(); }\n"
            "}\n"
            "// SAFETY: separated from site by fn code\n"
            "fn b() {\n"
            "    unsafe { two(); }\n"
            "}\n"
            "fn c() {\n"
            "    // SAFETY: attribute in the block\n"
            "    #[allow(unused_unsafe)]\n"
            "    unsafe { three(); }\n"
            "}\n"
            "fn d() {\n"
            "    unsafe { four(); } // SAFETY: same line\n"
            "}\n"
            "fn e() {\n"
            "    // SAFETY: block\n"
            "\n"
            "    unsafe { five(); }\n"
            "}\n"
        )
        sites = [
            s
            for s in ui.detect_sites(src, "src/lib.rs")
            if s["kind"] == "unsafe_block"
        ]
        by_item = {s["enclosing_item"]: s for s in sites}
        self.assertTrue(by_item["a"]["has_safety"])
        self.assertFalse(by_item["b"]["has_safety"])
        self.assertTrue(by_item["c"]["has_safety"])
        self.assertTrue(by_item["d"]["has_safety"])
        self.assertFalse(by_item["e"]["has_safety"])

    def test_safety_doc_only_for_unsafe_fn(self):
        src = (
            "/// # Safety\n"
            "/// Caller must uphold contract.\n"
            "pub unsafe fn a() {}\n"
            "/// # Safety\n"
            "fn b() {\n"
            "    unsafe { foo(); }\n"
            "}\n"
        )
        sites = ui.detect_sites(src, "src/lib.rs")
        fn_site = [s for s in sites if s["kind"] == "unsafe_fn"][0]
        block_site = [s for s in sites if s["kind"] == "unsafe_block"][0]
        self.assertTrue(fn_site["has_safety"])
        self.assertFalse(block_site["has_safety"])

    def test_safety_doc_heading_anywhere_in_contiguous_doc_block(self):
        src = (
            "/// Intro line.\n"
            "///\n"
            "/// # Safety\n"
            "/// line 4\n"
            "/// line 5\n"
            "/// line 6\n"
            "/// line 7\n"
            "#[inline]\n"
            "pub unsafe fn a() {}\n"
            "// SAFETY: comment form for unsafe fn\n"
            "unsafe fn b() {}\n"
            "/// # Safety\n"
            "fn c() {}\n"
        )
        sites = [s for s in ui.detect_sites(src, "src/lib.rs") if s["kind"] == "unsafe_fn"]
        by_item = {s["enclosing_item"]: s for s in sites}
        self.assertTrue(by_item["a"]["has_safety"])
        self.assertTrue(by_item["b"]["has_safety"])

    def test_safety_in_string_not_counted(self):
        src = (
            'let _ = "// SAFETY: fake";\n'
            "fn f() { unsafe { foo(); } }\n"
        )
        site = [s for s in ui.detect_sites(src, "src/lib.rs") if s["kind"] == "unsafe_block"][0]
        self.assertFalse(site["has_safety"])

    def test_covered_secondary_sites_and_missing_status(self):
        src = (
            "/// # Safety\n"                                      # 1
            "unsafe fn a() {\n"                                  # 2
            '    asm!("nop");\n'                                 # 3
            "    let x = ptr::read(p);\n"                        # 4
            "}\n"                                                # 5
            "fn b() {\n"                                         # 6
            "    // SAFETY: block\n"                             # 7
            "    unsafe {\n"                                     # 8
            "        core::ptr::write_volatile(q, 1);\n"         # 9
            "    }\n"                                            # 10
            "}\n"                                                # 11
            'asm!("nop");\n'                                     # 12
            "// SAFETY: top-level asm\n"                         # 13
            'global_asm!("nop");\n'                              # 14
            'extern "system" fn j(env: JNIEnv) {}\n'             # 15
            "unsafe impl Send for X {}\n"                        # 16
            "static mut G: u32 = 0;\n"                           # 17
        )
        sites = ui.detect_sites(src, "src/lib.rs")
        by_key = {(s["line"], s["kind"]): s for s in sites}

        self.assertEqual(by_key[(3, "asm")]["covered_by"], 2)
        self.assertEqual(by_key[(3, "asm")]["safety_status"], "covered")
        self.assertFalse(by_key[(3, "asm")]["missing_safety"])
        self.assertEqual(by_key[(4, "raw_ptr")]["covered_by"], 2)
        self.assertEqual(by_key[(4, "raw_ptr")]["safety_status"], "covered")
        self.assertEqual(by_key[(9, "volatile")]["covered_by"], 8)
        self.assertEqual(by_key[(9, "volatile")]["safety_status"], "covered")
        self.assertFalse(by_key[(9, "volatile")]["missing_safety"])

        # Uncovered secondary operations are missing SAFETY unless annotated.
        self.assertIsNone(by_key[(12, "asm")]["covered_by"])
        self.assertEqual(by_key[(12, "asm")]["safety_status"], "missing")
        self.assertTrue(by_key[(12, "asm")]["missing_safety"])
        self.assertIsNone(by_key[(14, "asm")]["covered_by"])
        self.assertEqual(by_key[(14, "asm")]["safety_status"], "safety")
        self.assertFalse(by_key[(14, "asm")]["missing_safety"])

        # FFI declarations are n/a, never missing.
        self.assertEqual(by_key[(15, "ffi")]["safety_status"], "n/a")
        self.assertFalse(by_key[(15, "ffi")]["missing_safety"])

        # Primary kinds are missing when they have no SAFETY coverage.
        self.assertTrue(by_key[(16, "unsafe_impl")]["missing_safety"])
        self.assertEqual(by_key[(16, "unsafe_impl")]["safety_status"], "missing")
        self.assertTrue(by_key[(17, "static_mut")]["missing_safety"])
        self.assertEqual(by_key[(17, "static_mut")]["safety_status"], "missing")
        self.assertFalse(by_key[(2, "unsafe_fn")]["missing_safety"])
        self.assertFalse(by_key[(8, "unsafe_block")]["missing_safety"])

    def test_cfg_test_module_marked_as_test(self):
        src = (
            "fn prod() { unsafe { a(); } }\n"
            "#[cfg(test)]\n"
            "mod tests {\n"
            "    #[test]\n"
            "    fn t() { unsafe { b(); } }\n"
            "}\n"
            "fn after() { unsafe { c(); } }\n"
        )
        sites = [s for s in ui.detect_sites(src, "src/lib.rs") if s["kind"] == "unsafe_block"]
        self.assertEqual([(s["line"], s["test"]) for s in sites], [(1, False), (5, True), (7, False)])

    def test_path_based_test_marking(self):
        for path in ("crates/x/tests/a.rs", "benches/b.rs", "fuzz/fuzz_targets/c.rs"):
            sites = ui.detect_sites("fn f() { unsafe { x(); } }\n", path)
            self.assertTrue(sites[0]["test"], path)
        sites = ui.detect_sites("fn f() { unsafe { x(); } }\n", "crates/x/src/lib.rs")
        self.assertFalse(sites[0]["test"])

    def test_static_mut_ignores_static_lifetime(self):
        src = (
            "fn f() -> &'static mut [u8] { panic!() }\n"
            "static mut REAL: u32 = 0;\n"
        )
        kinds = [k for _, k in self.kinds(src)]
        self.assertEqual(kinds, ["static_mut"])

    def test_enclosing_item(self):
        src = (
            "mod m {\n"
            "    impl Foo {\n"
            "        unsafe fn method(&self) {\n"
            "            unsafe { a(); }\n"
            "        }\n"
            "    }\n"
            "    trait Tr {\n"
            "        unsafe fn decl(&self);\n"
            "    }\n"
            "    fn free() { unsafe { b(); } }\n"
            "}\n"
        )
        sites = ui.detect_sites(src, "src/lib.rs")
        items = [(s["line"], s["kind"], s["enclosing_item"]) for s in sites]
        self.assertIn((3, "unsafe_fn", "method"), items)
        self.assertIn((4, "unsafe_block", "method"), items)
        self.assertIn((8, "unsafe_fn", "decl"), items)
        self.assertIn((10, "unsafe_block", "free"), items)

    def test_impl_block_name_ignores_for_and_generics(self):
        src = "unsafe impl<A: Sync> Send for CountingAlloc<A> { fn f() {} }\n"
        site = ui.detect_sites(src, "src/lib.rs")[0]
        self.assertEqual(site["kind"], "unsafe_impl")
        self.assertEqual(site["enclosing_item"], "CountingAlloc")


def run_cli(*args):
    return subprocess.run(
        [sys.executable, str(MODULE_PATH)] + [str(a) for a in args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )


class DriftCliTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.baseline = self.root / "baseline.json"
        subprocess.run(
            ["git", "init", "-q"],
            cwd=str(self.root),
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        subprocess.run(
            ["git", "add", rel],
            cwd=str(self.root),
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )

    def update_baseline(self):
        proc = run_cli("--root", self.root, "--update-baseline", self.baseline)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        return json.loads(self.baseline.read_text(encoding="utf-8"))

    def check(self):
        return run_cli("--root", self.root, "--check", self.baseline)

    def test_baseline_update_and_check_pass(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        baseline = self.update_baseline()
        self.assertEqual(
            baseline["files"]["src/lib.rs"],
            {"counts": {"unsafe_block": 1}, "missing_safety": {}},
        )
        proc = self.check()
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("OK", proc.stdout)

    def test_drift_increase_fails(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        self.update_baseline()
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n"
            "    // SAFETY: ok\n    unsafe { two(); }\n}\n",
        )
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("increase", proc.stdout)
        self.assertIn("unsafe_block", proc.stdout)
        self.assertIn("1 -> 2", proc.stdout)

    def test_drift_decrease_passes_with_note(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n"
            "    // SAFETY: ok\n    unsafe { two(); }\n}\n",
        )
        self.update_baseline()
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        proc = self.check()
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("decrease", proc.stdout)
        self.assertIn("2 -> 1", proc.stdout)

    def test_missing_safety_increase_fails(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        self.update_baseline()
        self.write("src/lib.rs", "fn f() {\n    unsafe { one(); }\n}\n")
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("missing SAFETY increase", proc.stdout)

    def test_new_unsafe_file_fails(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        self.update_baseline()
        self.write(
            "src/other.rs",
            "// SAFETY: ok\nfn g() { unsafe { two(); } }\n",
        )
        proc = self.check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("new unsafe file", proc.stdout)
        self.assertIn("src/other.rs", proc.stdout)

    def test_test_only_unsafe_is_not_in_drift_baseline(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        self.update_baseline()
        self.write(
            "src/lib.rs",
            "fn f() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n"
            "#[cfg(test)]\nmod tests {\n    fn t() { unsafe { two(); } }\n}\n",
        )
        self.write("tests/integration.rs", "fn t() { unsafe { three(); } }\n")
        proc = self.check()
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)

    def test_covered_secondary_and_ffi_do_not_count_as_missing_safety(self):
        self.write(
            "src/lib.rs",
            "fn f() {\n"
            "    // SAFETY: ok\n"
            "    unsafe { let _ = ptr::read(p); }\n"
            "}\n"
            'extern "C" fn declared() {}\n',
        )
        baseline = self.update_baseline()
        self.assertEqual(
            baseline["files"]["src/lib.rs"]["counts"],
            {"ffi": 1, "raw_ptr": 1, "unsafe_block": 1},
        )
        self.assertEqual(baseline["files"]["src/lib.rs"]["missing_safety"], {})
        proc = self.check()
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)

    def test_json_output_is_sorted_and_records_crate_lints(self):
        self.write(
            "demo/Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        )
        self.write(
            "demo/src/lib.rs",
            "#![forbid(unsafe_code)]\nfn b() { unsafe { two(); } }\n"
            "fn a() {\n    // SAFETY: ok\n    unsafe { one(); }\n}\n",
        )
        out = self.root / "out.json"
        proc = run_cli("--root", self.root, "--json", out)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        payload = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(
            payload["crates"]["demo"]["lint"], "#![forbid(unsafe_code)]"
        )
        sites = payload["sites"]
        self.assertEqual([s["line"] for s in sites], [2, 5])
        self.assertTrue(sites[0]["has_safety"] is False)
        self.assertTrue(sites[1]["has_safety"] is True)

    def test_markdown_output_has_crate_and_file_tables(self):
        self.write(
            "demo/Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        )
        self.write(
            "demo/src/lib.rs",
            "#![deny(unsafe_code)]\n// SAFETY: ok\nfn a() { unsafe { one(); } }\n",
        )
        out = self.root / "out.md"
        proc = run_cli("--root", self.root, "--markdown", out)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        text = out.read_text(encoding="utf-8")
        self.assertIn("## Summary per crate", text)
        self.assertIn("## Per-file", text)
        self.assertIn("#![deny(unsafe_code)]", text)
        self.assertIn("demo/src/lib.rs", text)


if __name__ == "__main__":
    unittest.main()
