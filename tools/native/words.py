#!/usr/bin/env python3
"""Ключи словаря в нативных приложениях и ядре: каждый t("…") должен быть в apps/ui/i18n/locales/ru.json.

Ключ с подстановкой ("record.\\(kind)") проверяется по началу: хотя бы один такой ключ в словаре есть.
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORDS = json.loads((ROOT / "apps/ui/i18n/locales/ru.json").read_text())
PLACES = [("apps/apple", "*.swift"), ("apps/android", "*.kt"), ("apps/windows", "*.cs"), ("crates/client/app/src", "*.rs")]
CALL = re.compile(r'(?<![\w.])(?:t|show|toast|toast_error|T)\(\s*((?:[^()"]*\?\s*)?"[^"]*"(?:\s*:\s*"[^"]*")*)')
SPLIT = re.compile(r"\\\(|\$\{|\{|\$")


def has(key):
    node = WORDS
    for part in key.split("."):
        if not isinstance(node, dict) or part not in node:
            return False
        node = node[part]
    return isinstance(node, str)


def prefix(key):
    head = key.rsplit(".", 1)[0]
    node = WORDS
    for part in head.split("."):
        if not isinstance(node, dict) or part not in node:
            return False
        node = node[part]
    return True


bad = []
for place, mask in PLACES:
    for file in (ROOT / place).rglob(mask) if (ROOT / place).exists() else []:
        if "/build/" in str(file) or "/Generated/" in str(file):
            continue
        for n, line in enumerate(file.read_text().split("\n"), 1):
            for group in CALL.findall(line):
                for key in re.findall(r'"([^"]*)"', group):
                    dynamic = SPLIT.split(key)[0]
                    if not re.fullmatch(r"[A-Za-z_][\w-]*(\.[\w-]*)+", dynamic):
                        continue
                    ok = has(key) if dynamic == key else prefix(dynamic)
                    if not ok and not (dynamic == key and key.endswith(".")):
                        bad.append(f"{file.relative_to(ROOT)}:{n}: {key}")
print("\n".join(sorted(set(bad))) or "ключи на месте")
sys.exit(bool(bad))
