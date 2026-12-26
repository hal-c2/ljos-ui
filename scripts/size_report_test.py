#!/usr/bin/env python3
"""Tests for size_report.py: python3 scripts/size_report_test.py"""

import io
import json
import os
import runpy
import shutil
import stat
import struct
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

SCRIPT = str(Path(__file__).resolve().parent / "size_report.py")
size_report = runpy.run_path(SCRIPT, run_name="size_report")
owner = size_report["owner"]
family = size_report["family"]
attribute = size_report["attribute"]
by_family = size_report["by_family"]
elf_sections = size_report["elf_sections"]
check = size_report["check"]
Rodata = size_report["Rodata"]
elf_section = size_report["elf_section"]
update = size_report["update"]
table = size_report["table"]
total = size_report["total"]
main = size_report["main"]
Failure = size_report["Failure"]


def elf(sections, wide=True, order="<", extended=False):
    """An ELF file of SECTIONS, (name, type, size) or (name, type, size, address) each, with no
    program: only what the report reads."""
    sections = [s if len(s) == 4 else (*s, 0) for s in sections]
    names = b"\0"
    at = {}
    for name, _, _, _ in sections + [(".shstrtab", 3, 0, 0)]:
        at[name] = len(names)
        names += name.encode() + b"\0"
    layout = order + ("IIQQQQIIQQ" if wide else "IIIIIIIIII")
    entsize = struct.calcsize(layout)
    ehsize = 64 if wide else 52
    body = bytearray(ehsize)
    offsets = []
    for _, kind, size, _ in sections:
        offsets.append(len(body))
        if kind != 8:  # SHT_NOBITS takes no file bytes
            body += b"\xab" * size
    names_at = len(body)
    body += names
    shoff = len(body)
    count = len(sections) + 2
    names_index = count - 1
    # The first header is SHT_NULL; under extended numbering it carries the count and the names' index.
    first = (0, 0, 0, 0, 0, count if extended else 0, names_index if extended else 0, 0, 0, 0)
    headers = [struct.pack(layout, *first)]
    for (name, kind, size, address), off in zip(sections, offsets):
        headers.append(struct.pack(layout, at[name], kind, 0, address, off, size, 0, 0, 1, 0))
    headers.append(struct.pack(layout, at[".shstrtab"], 3, 0, 0, names_at, len(names), 0, 0, 1, 0))
    body += b"".join(headers)
    ident = b"\x7fELF" + bytes([2 if wide else 1, 1 if order == "<" else 2, 1]) + bytes(9)
    body[:16] = ident
    if wide:
        body[0x28:0x30] = struct.pack(order + "Q", shoff)
        body[0x3A:0x40] = struct.pack(order + "HHH", entsize, 0 if extended else count,
                                      0xFFFF if extended else names_index)
    else:
        body[0x20:0x24] = struct.pack(order + "I", shoff)
        body[0x2E:0x34] = struct.pack(order + "HHH", entsize, count, names_index)
    return bytes(body)


class Owner(unittest.TestCase):
    def test_a_generic_of_the_standard_library_is_its_parameters_crate(self):
        self.assertEqual(owner("core::ptr::drop_in_place<alloc::vec::Vec<ljos_quick::item::Item>>"), "ljos_quick")

    def test_a_trait_impl_is_the_implementing_types_crate(self):
        self.assertEqual(owner("<ljos_text::Shaper as core::fmt::Debug>::fmt"), "ljos_text")
        self.assertEqual(owner("<impl core::fmt::Debug for ljos_ir::Value>::fmt"), "ljos_ir")

    def test_a_container_of_a_crates_type_is_that_crates(self):
        self.assertEqual(owner("hashbrown::raw::RawTable<(u32, zbus::Message)>::reserve_rehash"), "zbus")

    def test_the_standard_library_alone_is_its_own(self):
        self.assertEqual(owner("core::fmt::write"), "core")
        self.assertEqual(family("core"), "standard library")

    def test_a_path_segment_after_a_colon_is_not_a_crate(self):
        # `fmt` follows `core::`, `h0123` follows the path's own `::`.
        self.assertEqual(owner("std::io::Write::write_fmt::h0123abcd"), "std")

    def test_symbols_without_a_path_go_to_buckets(self):
        self.assertEqual(owner("__FRAME_END__"), "[unwind tables]")
        self.assertEqual(owner("GCC_except_table123"), "[unwind tables]")
        self.assertEqual(owner("sqlite3VdbeExec"), "[sqlite C]")
        self.assertEqual(owner("ring_core_0_17_8_aes_nohw_encrypt"), "[ring C]")
        self.assertEqual(owner("ecp_nistz256_point_add"), "[ring C]")
        self.assertEqual(owner("JS_NewContext"), "[quickjs C]")
        self.assertEqual(owner("lre_exec"), "[quickjs C]")
        self.assertEqual(owner("anon.0f3a.12.llvm.42"), "[anon rodata/consts]")
        self.assertEqual(owner("memcpy"), "[C/other]")


class Family(unittest.TestCase):
    def test_a_crate_is_in_the_first_family_its_whole_name_matches(self):
        self.assertEqual(family("ljos_compiler"), "compiler / parser (malleable builds)")
        self.assertEqual(family("wgpu_core"), "gpu (wgpu)")
        self.assertEqual(family("ljos_quick"), "engine core (quick/controls/engine/reactive/ir/styles)")
        self.assertEqual(family("[quickjs C]"), "script engine")
        self.assertEqual(family("[unwind tables]"), "unwind tables")

    def test_a_name_that_only_starts_like_a_family_is_other(self):
        self.assertEqual(family("ringbuf"), "other")


class Attribute(unittest.TestCase):
    LINES = [
        "0000000000001000 0000000000000100 T ljos_quick::item::Item::new\n",
        "0000000000002000 0000000000000010 t <ljos_quick::Text as core::fmt::Debug>::fmt\n",
        "0000000000003000 0000000000000040 r anon.1234.0\n",
        "0000000000004000 0000000000000020 D ljos_ir::TABLE\n",
        "0000000000005000 0000000000000008 B ljos_quick::COUNTER\n",  # .bss: no bytes in the file
        "0000000000006000 0000000000000004 W weak_symbol\n",
        "not a line\n",
    ]

    def test_code_and_data_are_charged_to_their_crates(self):
        self.assertEqual(attribute(self.LINES), {
            "ljos_quick": 0x110,
            "[anon rodata/consts]": 0x40,
            "ljos_ir": 0x20,
        })

    def test_families_sum_their_crates(self):
        families = by_family(attribute(self.LINES))
        self.assertEqual(families["engine core (quick/controls/engine/reactive/ir/styles)"], 0x130)
        self.assertEqual(families["other"], 0x40)


class WhatRodataHolds(unittest.TestCase):
    LINES = [
        "0000000000001000 0000000000000100 T ljos_quick::item::Item::new\n",
        "0000000000010000 0000000000500000 r anon.a1c5.83.llvm.1\n",
        "0000000000510000 0000000000000300 R ljos_styles::PACK_BYTES\n",
        "0000000000510300 0000000000000200 r brotli::dictionary::DICT\n",
        "0000000000510500 0000000000000010 r encoding_rs::data::SMALL\n",
        "0000000000900000 0000000000000800 r __FRAME_END__\n",  # .eh_frame, after .rodata
    ]

    def test_only_symbols_at_rodatas_addresses_count(self):
        rodata = Rodata(0x10000, 0x600000)
        crates = attribute(self.LINES, rodata=rodata)
        self.assertEqual(crates["[unwind tables]"], 0x800)
        held = rodata.result()
        self.assertEqual(held["bytes"], 0x600000)
        self.assertEqual(held["in_symbols"], 0x500000 + 0x300 + 0x200 + 0x10)
        self.assertNotIn("[unwind tables]", held["crates"])
        self.assertNotIn("ljos_quick", held["crates"])
        self.assertEqual(list(held["crates"])[0], "[anon rodata/consts]")

    def test_an_embedded_file_is_one_of_the_largest_by_its_size(self):
        rodata = Rodata(0x10000, 0x600000, largest=2)
        attribute(self.LINES, rodata=rodata)
        largest = rodata.result()["largest"]
        self.assertEqual(largest, [
            {"name": "anon.a1c5.83.llvm.1", "crate": "[anon rodata/consts]", "bytes": 0x500000},
            {"name": "ljos_styles::PACK_BYTES", "crate": "ljos_styles", "bytes": 0x300},
        ])

    def test_the_largest_are_the_same_whatever_order_nm_lists_them_in(self):
        one, two = Rodata(0x10000, 0x600000, largest=3), Rodata(0x10000, 0x600000, largest=3)
        attribute(self.LINES, rodata=one)
        attribute(list(reversed(self.LINES)), rodata=two)
        self.assertEqual(one.result(), two.result())

    def test_a_table_names_the_largest_in_rodata(self):
        report = {"name": "ljos", "profile": "release", "bytes": {"stripped": 9_000_000, "gzip9": 1},
                  "sections": {".rodata": 6_000_000}, "families": {},
                  "rodata": {"bytes": 6_000_000, "in_symbols": 5_500_000, "crates": {},
                             "largest": [{"name": "ljos_styles::PACK_BYTES", "crate": "ljos_styles",
                                          "bytes": 5_250_000}]}}
        f = tempfile.NamedTemporaryFile("w", suffix=".json", delete=False)
        json.dump(report, f)
        f.close()
        self.addCleanup(os.unlink, f.name)
        self.assertIn("| ljos_styles::PACK_BYTES 5.25 MB |", table([f.name]))


class Sections(unittest.TestCase):
    SECTIONS = [(".text", 1, 300), (".rodata", 1, 120), (".eh_frame", 1, 40), (".bss", 8, 999)]

    def write(self, data):
        f = tempfile.NamedTemporaryFile(delete=False)
        f.write(data)
        f.close()
        self.addCleanup(os.unlink, f.name)
        return f.name

    def test_a_sections_address_and_size_are_found_by_name(self):
        path = self.write(elf([(".text", 1, 300, 0x1000), (".rodata", 1, 120, 0x2000)]))
        self.assertEqual(elf_section(path, ".rodata"), (0x2000, 120))
        self.assertIsNone(elf_section(path, ".data"))

    def test_a_64_bit_programs_sections_are_read(self):
        sections = elf_sections(self.write(elf(self.SECTIONS)))
        self.assertEqual(sections[".text"], 300)
        self.assertEqual(sections[".rodata"], 120)
        self.assertEqual(sections[".eh_frame"], 40)
        self.assertNotIn(".bss", sections)
        self.assertNotIn("", sections)

    def test_a_32_bit_big_endian_programs_sections_are_read(self):
        sections = elf_sections(self.write(elf(self.SECTIONS, wide=False, order=">")))
        self.assertEqual(sections[".text"], 300)
        self.assertEqual(sections[".eh_frame"], 40)

    def test_the_extended_section_count_is_read_from_the_first_header(self):
        sections = elf_sections(self.write(elf(self.SECTIONS, extended=True)))
        self.assertEqual(sections[".rodata"], 120)

    def test_a_file_that_is_not_elf_says_so(self):
        with self.assertRaisesRegex(Failure, "not an ELF program"):
            elf_sections(self.write(b"MZ\x90\x00" + bytes(60)))


class Budget(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir)

    def file(self, name, data):
        path = os.path.join(self.dir, name)
        with open(path, "w", encoding="utf-8") as f:
            json.dump(data, f)
        return path

    def report(self, stripped, **extra):
        return self.file("size.json", dict({
            "name": "hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
            "bytes": {"stripped": stripped, "gzip9": 1, "unstripped": 2},
        }, **extra))

    def budget(self, size, **extra):
        return self.file("budget.json", dict({
            "app": "bench/hello", "profile": "small", "target": "x86_64-unknown-linux-gnu",
            "measure": "stripped", "growth_percent": 2, "bytes": size,
        }, **extra))

    def test_growth_past_two_percent_fails_naming_the_budget_the_size_and_the_growth(self):
        ok, said = check(self.report(1_030_000), self.budget(1_000_000))
        self.assertFalse(ok)
        for part in ("budget.json", "1030000 bytes", "3.00 % over", "1000000 bytes", "allows 2 %"):
            self.assertIn(part, said)

    def test_growth_of_exactly_two_percent_passes(self):
        ok, said = check(self.report(1_020_000), self.budget(1_000_000))
        self.assertTrue(ok, said)
        self.assertIn("2.00 % over", said)

    def test_one_byte_past_two_percent_fails(self):
        ok, _ = check(self.report(1_020_001), self.budget(1_000_000))
        self.assertFalse(ok)

    def test_shrinking_passes(self):
        ok, said = check(self.report(900_000), self.budget(1_000_000))
        self.assertTrue(ok)
        self.assertIn("10.00 % under", said)

    def test_a_budget_with_no_bytes_yet_fails_saying_how_to_measure_it(self):
        ok, said = check(self.report(900_000), self.budget(None))
        self.assertFalse(ok)
        self.assertIn("bench:size --update", said)

    def test_a_failure_names_the_command_that_measures_its_own_budget(self):
        # The ljos command's budget is measured by bench:size --cli --update; the
        # minimal app's command would overwrite the other budget.
        cli = "mise run bench:size --cli --update"
        ok, said = check(self.report(1_030_000), self.budget(1_000_000), cli)
        self.assertFalse(ok)
        self.assertIn(cli, said)
        ok, said = check(self.report(900_000), self.budget(None), cli)
        self.assertFalse(ok)
        self.assertIn(cli, said)

    def test_another_profile_does_not_compare(self):
        ok, said = check(self.report(900_000, profile="release"), self.budget(1_000_000))
        self.assertFalse(ok)
        self.assertIn("do not compare", said)

    def test_another_applications_report_does_not_compare(self):
        # Both applications are built for one profile and target.
        watch = self.report(900_000, name="smartwatch")
        ok, said = check(watch, self.budget(1_000_000))
        self.assertFalse(ok)
        self.assertIn("bench/hello", said)
        self.assertIn("smartwatch", said)
        self.assertIn("do not compare", said)
        with self.assertRaisesRegex(Failure, "by hand"):
            update(watch, self.budget(None))
        ok, said = check(watch, self.budget(1_000_000, app="examples/smartwatch"))
        self.assertTrue(ok, said)

    def test_another_compiler_is_said(self):
        ok, said = check(self.report(900_000, rustc="rustc 1.99.0"), self.budget(1_000_000, rustc="rustc 1.98.1"))
        self.assertTrue(ok)
        self.assertIn("measured with rustc 1.98.1, this with rustc 1.99.0", said)

    def test_update_writes_the_reports_size_and_keeps_the_growth(self):
        budget = self.budget(None, growth_percent=3)
        update(self.report(1_234_567, rustc="rustc 1.98.1"), budget)
        with open(budget, encoding="utf-8") as f:
            written = json.load(f)
        self.assertEqual(written["bytes"], 1_234_567)
        self.assertEqual(written["growth_percent"], 3)
        self.assertEqual(written["rustc"], "rustc 1.98.1")
        self.assertEqual(written["app"], "bench/hello")

    def test_update_refuses_another_target(self):
        with self.assertRaisesRegex(Failure, "by hand"):
            update(self.report(1, target="aarch64-unknown-linux-gnu"), self.budget(None))

    def test_the_command_line_exits_1_past_the_budget(self):
        report, budget = self.report(1_030_000), self.budget(1_000_000)
        err = io.StringIO()
        with redirect_stderr(err), redirect_stdout(io.StringIO()):
            self.assertEqual(main(["check", report, "--budget", budget]), 1)
        self.assertIn("3.00 % over", err.getvalue())


class Total(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir)

    def report(self, name, stripped, gzip9, **extra):
        path = os.path.join(self.dir, name.replace("/", "_") + ".size.json")
        with open(path, "w", encoding="utf-8") as f:
            json.dump(dict({
                "name": name, "profile": "dylib", "target": "x86_64-unknown-linux-gnu", "rustc": "rustc 1.98.1",
                "bytes": {"stripped": stripped, "gzip9": gzip9, "unstripped": (stripped or 0) * 2},
            }, **extra), f)
        return path

    def test_a_set_weighs_each_file_and_their_sum(self):
        paths = [self.report("bin/app", 1_000, 400), self.report("lib/libljos_dylib-0a1b.so", 90_000, 30_000),
                 self.report("lib/libstd-2c3d.so", 2_000, 900)]
        got = total(paths, name="app")
        self.assertEqual(got["name"], "app")
        self.assertEqual(got["bytes"], {"stripped": 93_000, "gzip9": 31_300, "unstripped": 186_000})
        self.assertEqual(list(got["files"]), ["bin/app", "lib/libljos_dylib-0a1b.so", "lib/libstd-2c3d.so"])
        self.assertEqual(got["files"]["bin/app"]["stripped"], 1_000)
        self.assertEqual((got["profile"], got["target"]), ("dylib", "x86_64-unknown-linux-gnu"))

    def test_files_of_two_builds_do_not_add_up(self):
        paths = [self.report("bin/app", 1_000, 400), self.report("lib/x.so", 1_000, 400, profile="small")]
        with self.assertRaises(Failure) as said:
            total(paths)
        self.assertIn("of one build", str(said.exception))

    def test_a_file_with_no_stripped_size_is_no_part_of_a_total(self):
        # A budget's check reads the total's stripped size, so a report
        # without one would pass a set under budget that it never weighed.
        for stripped in (0, None):
            paths = [self.report("bin/app", 1_000, 400), self.report("lib/x.so", stripped, 400)]
            with self.subTest(stripped=stripped), self.assertRaises(Failure) as said:
                total(paths)
            self.assertIn("no stripped size", str(said.exception))

    def test_a_total_says_which_rustc_built_the_set(self):
        got = total([self.report("bin/app", 1_000, 400), self.report("lib/libstd-2c3d.so", 2_000, 900)])
        self.assertEqual(got["rustc"], "rustc 1.98.1")

    def test_the_command_line_writes_a_total_a_budget_checks(self):
        paths = [self.report("bin/app", 1_000, 400), self.report("lib/libstd-2c3d.so", 2_000, 900)]
        out = os.path.join(self.dir, "set.size.json")
        with redirect_stdout(io.StringIO()) as said:
            self.assertEqual(main(["total", *paths, "--json", out, "--name", "app"]), 0)
        self.assertIn("the set", said.getvalue())
        budget = os.path.join(self.dir, "budget.json")
        with open(budget, "w", encoding="utf-8") as f:
            json.dump({"profile": "dylib", "target": "x86_64-unknown-linux-gnu", "bytes": 3_000}, f)
        ok, _ = check(out, budget)
        self.assertTrue(ok)


@unittest.skipUnless(os.name == "posix", "the stand-in tools are shell scripts")
class Report(unittest.TestCase):
    """The report end to end, with stand-ins for strip and nm: what it runs and what it writes."""

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir)
        program = os.path.join(self.dir, "app.unstripped")
        with open(program, "wb") as f:
            # .rodata at 0x3000 holds Attribute.LINES's anonymous constant.
            f.write(elf([(".text", 1, 4000), (".rodata", 1, 0x100, 0x3000), (".symtab", 2, 500)]))
        self.program = program
        tools = os.path.join(self.dir, "bin")
        os.mkdir(tools)
        # strip --strip-all -o OUT IN: a copy stands in; the sections are the input's.
        self.tool(tools, "strip", 'cp "$4" "$3"\necho "$*" >> "$(dirname "$0")/ran"\n')
        listing = "".join(Attribute.LINES)
        self.tool(tools, "nm", f'echo "$*" >> "$(dirname "$0")/ran"\ncat <<\'EOF\'\n{listing}EOF\n')
        saved = {k: os.environ.get(k) for k in ("PATH", "NM", "STRIP")}

        def restore():
            for k, v in saved.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v
        self.addCleanup(restore)
        os.environ.pop("NM", None)
        os.environ.pop("STRIP", None)
        os.environ["PATH"] = tools + os.pathsep + os.environ.get("PATH", "")
        self.tools = tools

    @staticmethod
    def tool(where, name, body):
        path = os.path.join(where, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write("#!/bin/sh\n" + body)
        os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)

    def test_the_report_strips_lists_and_writes_size_json(self):
        out = os.path.join(self.dir, "out", "hello")
        written = os.path.join(self.dir, "out", "hello.size.json")
        printed = io.StringIO()
        with redirect_stdout(printed):
            status = main(["report", self.program, "--stripped", out, "--json", written,
                           "--profile", "small", "--target", "x86_64-unknown-linux-gnu", "--rustc", "rustc 1.98.1"])
        self.assertEqual(status, 0)
        with open(written, encoding="utf-8") as f:
            report = json.load(f)
        self.assertEqual(report["name"], "hello")
        self.assertEqual(report["profile"], "small")
        self.assertEqual(report["target"], "x86_64-unknown-linux-gnu")
        self.assertEqual(report["bytes"]["stripped"], os.path.getsize(out))
        self.assertGreater(report["bytes"]["gzip9"], 0)
        self.assertEqual(report["sections"][".text"], 4000)
        self.assertEqual(report["crates"]["ljos_quick"], 0x110)
        self.assertEqual(report["symbols"]["total"], 0x170)
        self.assertEqual(report["tools"], {"strip": "strip", "nm": "nm"})
        self.assertEqual(report["rodata"]["crates"], {"[anon rodata/consts]": 0x40})
        self.assertEqual(report["rodata"]["largest"][0]["name"], "anon.1234.0")
        text = printed.getvalue()
        for part in ("stripped", "gzip -9", ".text", "by family", "by crate", "ljos_quick",
                     "what .rodata holds", "the largest in .rodata", "anon.1234.0"):
            self.assertIn(part, text)
        with open(os.path.join(self.tools, "ran"), encoding="utf-8") as f:
            ran = f.read()
        self.assertIn("--strip-all -o", ran)
        self.assertIn("-C -S --size-sort --defined-only", ran)
        row = table([written]).splitlines()[2]
        self.assertTrue(row.startswith("| hello | small | "), row)

    def test_a_cross_build_asks_for_the_targets_tools_first(self):
        self.tool(self.tools, "aarch64-linux-gnu-strip", 'cp "$4" "$3"\n')
        self.tool(self.tools, "aarch64-linux-gnu-nm", "printf '0 10 T ljos_ir::f\\n'\n")
        out = os.path.join(self.dir, "arm")
        with redirect_stdout(io.StringIO()):
            status = main(["report", self.program, "--stripped", out, "--json", out + ".size.json",
                           "--target", "aarch64-unknown-linux-gnu", "--cross"])
        self.assertEqual(status, 0)
        with open(out + ".size.json", encoding="utf-8") as f:
            report = json.load(f)
        self.assertEqual(report["tools"], {"strip": "aarch64-linux-gnu-strip", "nm": "aarch64-linux-gnu-nm"})
        self.assertEqual(report["crates"], {"ljos_ir": 0x10})


if __name__ == "__main__":
    unittest.main()
