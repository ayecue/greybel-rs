// Writes GreyScript.tmLanguage, the GreyScript syntax for Sublime Text, from the repository's TextMate grammar:
//
//   node make-syntax.ts <folder>
//
// <folder> is where Sublime Text finds it, such as its Packages/User folder.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const GRAMMAR = join(
  import.meta.dirname,
  "../../greybel/ts/greyscript-textmate/src/greyscript.tmLanguage.json",
);

const CAPTURE_KEYS = [
  "captures",
  "beginCaptures",
  "endCaptures",
  "whileCaptures",
];

type Rule = Record<string, unknown>;

// Sublime Text refuses a grammar with `patterns` in a capture, so a capture retains only its name.
function removeCapturePatterns(value: unknown): void {
  if (Array.isArray(value)) {
    value.forEach(removeCapturePatterns);

    return;
  }

  if (typeof value !== "object" || value === null) {
    return;
  }

  for (const [key, item] of Object.entries(value)) {
    if (CAPTURE_KEYS.includes(key)) {
      const captures = item as Record<string, Rule>;

      for (const [group, capture] of Object.entries(captures)) {
        delete capture.patterns;

        if (Object.keys(capture).length === 0) {
          delete captures[group];
        }
      }
    }

    removeCapturePatterns(item);
  }
}

function escape(text: string): string {
  return text
    .replaceAll("\r\n", "\n")
    .replaceAll("\r", "\n")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

function writeValue(value: unknown, depth: number, lines: string[]): void {
  const indent = "\t".repeat(depth);

  if (typeof value === "string") {
    lines.push(`${indent}<string>${escape(value)}</string>`);
  } else if (typeof value === "boolean") {
    lines.push(`${indent}<${value}/>`);
  } else if (typeof value === "number") {
    const tag = Number.isInteger(value) ? "integer" : "real";

    lines.push(`${indent}<${tag}>${value}</${tag}>`);
  } else if (Array.isArray(value)) {
    if (value.length === 0) {
      lines.push(`${indent}<array/>`);

      return;
    }

    lines.push(`${indent}<array>`);
    for (const item of value) {
      writeValue(item, depth + 1, lines);
    }
    lines.push(`${indent}</array>`);
  } else if (typeof value === "object" && value !== null) {
    const entries = Object.entries(value);

    if (entries.length === 0) {
      lines.push(`${indent}<dict/>`);

      return;
    }

    lines.push(`${indent}<dict>`);
    for (const [key, item] of entries) {
      lines.push(`${indent}\t<key>${escape(key)}</key>`);
      writeValue(item, depth + 1, lines);
    }
    lines.push(`${indent}</dict>`);
  } else {
    throw new Error(`a plist can't hold ${String(value)}`);
  }
}

const folder = process.argv[2];

if (folder === undefined) {
  console.error("usage: node make-syntax.ts <folder>");
  process.exit(1);
}

const grammar = JSON.parse(readFileSync(GRAMMAR, "utf8"));

removeCapturePatterns(grammar);
grammar.fileTypes = ["src"];

const lines = [
  '<?xml version="1.0" encoding="UTF-8"?>',
  '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">',
  '<plist version="1.0">',
];

writeValue(grammar, 0, lines);
lines.push("</plist>", "");

const output = join(folder, "GreyScript.tmLanguage");

writeFileSync(output, lines.join("\n"));
console.log(`wrote ${output}`);
