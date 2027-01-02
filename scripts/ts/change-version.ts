/*
 * Copyright (c) 2026-2027. caoccao.com Sam Cao
 * All rights reserved.

 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at

 * http://www.apache.org/licenses/LICENSE-2.0

 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

class ChangeVersion {
  private readonly productionVersion: string;
  private readonly rootDirPath: string;
  private readonly snapshotVersion: string;

  constructor(productionVersion: string, snapshotVersion: string) {
    this.productionVersion = productionVersion;
    this.rootDirPath = resolve(import.meta.dirname, "../..");
    this.snapshotVersion = snapshotVersion;
  }

  private _change(filePath: string, patterns: RegExp[], isSnapshot = true) {
    const sourceFilePath = join(this.rootDirPath, filePath);
    if (!existsSync(sourceFilePath)) {
      console.error(`${sourceFilePath} is not found.`);
      process.exitCode = 1;
      return;
    }
    console.info(`Processing ${sourceFilePath}.`);

    const newVersion = isSnapshot ? this.snapshotVersion : this.productionVersion;
    const currentContent = readFileSync(sourceFilePath, "utf8");
    const positionGroups: Array<{ start: number; end: number }> = [];

    // Collect offsets before replacing versions of potentially different lengths.
    for (const pattern of patterns) {
      for (const match of currentContent.matchAll(pattern)) {
        const matchedString = match[0];
        const currentVersion = match.groups?.version;
        if (!currentVersion) {
          continue;
        }
        if (newVersion === currentVersion) {
          console.warn(`  Ignored ${matchedString}`);
          continue;
        }

        console.info(`  ${matchedString} => ${newVersion}`);
        const start = match.index + matchedString.indexOf(currentVersion);
        positionGroups.push({ start, end: start + currentVersion.length });
      }
    }

    if (positionGroups.length === 0) {
      return;
    }

    positionGroups.sort((a, b) => a.start - b.start);
    let newContent = "";
    let lastEnd = 0;
    for (const { start, end } of positionGroups) {
      newContent += currentContent.slice(lastEnd, start) + newVersion;
      lastEnd = end;
    }
    newContent += currentContent.slice(lastEnd);
    writeFileSync(sourceFilePath, newContent);
  }

  /**
   * Warns when the release notes have no section for the new version yet.
   */
  private _checkReleaseNotes(isSnapshot = true) {
    const filePath = join(this.rootDirPath, "docs/release_notes.md");
    const version = isSnapshot ? this.snapshotVersion : this.productionVersion;
    const heading = new RegExp(`^## ${version.replaceAll(".", "\\.")}\\s*$`, "m");
    if (heading.test(readFileSync(filePath, "utf8"))) {
      console.info(`docs/release_notes.md has a section for ${version}.`);
    } else {
      console.warn(`docs/release_notes.md has no "## ${version}" section yet.`);
    }
  }

  /**
   * Records the new workspace versions in Cargo.lock.
   */
  private _updateCargoLock() {
    console.info("Running cargo update -w.");
    const { error, status, stderr } = spawnSync("cargo", ["update", "-w"], {
      cwd: this.rootDirPath,
      encoding: "utf8",
    });
    if (status !== 0) {
      console.error(`cargo update -w failed: ${error?.message ?? stderr}`);
      process.exitCode = 1;
    }
  }

  change() {
    this._change(".github/workflows/linux_build.yml", [
      /^\s*BATCH_MKV_EXTRACT_VERSION:\s*(?<version>\d+\.\d+\.\d+)/gim,
    ]);
    this._change(".github/workflows/macos_build.yml", [
      /^\s*BATCH_MKV_EXTRACT_VERSION:\s*(?<version>\d+\.\d+\.\d+)/gim,
    ]);
    this._change(".github/workflows/windows_build.yml", [
      /^\s*BATCH_MKV_EXTRACT_VERSION:\s*(?<version>\d+\.\d+\.\d+)/gim,
    ]);
    this._change("crates/bme-app/Cargo.toml", [/^version\s*=\s*"(?<version>\d+\.\d+\.\d+)"/gim]);
    this._change("crates/bme-core/Cargo.toml", [/^version\s*=\s*"(?<version>\d+\.\d+\.\d+)"/gim]);
    this._change("crates/bme-platform/Cargo.toml", [
      /^version\s*=\s*"(?<version>\d+\.\d+\.\d+)"/gim,
    ]);
    this._change("crates/bme-app/packaging/macos/Info.plist", [
      /<key>CFBundleVersion<\/key>\s*<string>(?<version>\d+\.\d+\.\d+)<\/string>/gim,
    ]);
    this._updateCargoLock();
    this._checkReleaseNotes();
  }
}

const changeVersion = new ChangeVersion("1.0.0", "1.1.0");
changeVersion.change();
